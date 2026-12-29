//! Port of `Uploader`: takes a file in chunks, checks it and makes a
//! temporary upload of it.
//!
//! Upstream: symfony/ux-upload src/Uploader.php

mod gzip;

use std::fmt;
use std::result::Result as StdResult;
use std::sync::Arc;

use php_value::clock::time;
use php_value::random::random_array;
use php_value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};
use symfony_lock::LockInterface;
use symfony_lock::lock_factory::{DEFAULT_TTL, LockFactory};

use crate::event::{
    UploadAssembledEvent, UploadFailedEvent, UploadProgressEvent, UploadStartedEvent,
};
use crate::exception::{Error, Result};
use crate::php::{get, get_int, get_string, get_text, hash_equals, nullable, sha256};
use crate::security::UploadContext;
use crate::storage::abstract_storage::lock_factory;
use crate::storage::{AssembledUpload, StorageInterface};
use crate::token::upload_token_handler::at;
use crate::upload::{
    PendingUpload, UploadProgress, UploadedFile, UploadedFileAccess, UploadedFileArguments,
};
use crate::uploader_interface::{ChunkData, NewUpload, UploaderConfig, UploaderInterface};
use crate::url::UploadUrlGeneratorInterface;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\Uploader";

/// The optional arguments of `new Uploader(…)`.
#[derive(Debug, Clone)]
pub struct UploaderOptions {
    /// `$name`.
    pub name: String,
    /// `$chunkSize`, in bytes.
    pub chunk_size: i64,
    /// `$parallelChunks`.
    pub parallel_chunks: i64,
    /// `$compressionEnabled`.
    pub compression_enabled: bool,
    /// `$maxSize`, in bytes; 0 is no limit.
    pub max_size: i64,
    /// `$allowedTypes`.
    pub allowed_types: Vec<String>,
    /// `$integrityAlgorithm`.
    pub integrity_algorithm: String,
    /// `$lockFactory`. The default store locks files of the host, so a
    /// distributed deployment needs another one.
    pub lock_factory: Option<LockFactory>,
    /// `$completedTtl`, in seconds.
    pub completed_ttl: i64,
    /// `$maxPendingPerOwner`.
    pub max_pending_per_owner: i64,
    /// `$distributedLockGuaranteed`.
    pub distributed_lock: DistributedLock,
    /// `$uploadedFileAccess`.
    pub uploaded_file_access: Option<UploadedFileAccess>,
}

/// Whether all hosts share the lock store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DistributedLock {
    /// The configuration says that they do.
    Guaranteed,
    /// Nothing says so.
    #[default]
    Unknown,
}

impl Default for UploaderOptions {
    fn default() -> Self {
        Self {
            name: "default".to_owned(),
            chunk_size: 5 * 1024 * 1024,
            parallel_chunks: 3,
            compression_enabled: false,
            max_size: Uploader::DEFAULT_MAX_SIZE,
            allowed_types: Vec::new(),
            integrity_algorithm: "sha256".to_owned(),
            lock_factory: None,
            completed_ttl: Uploader::DEFAULT_COMPLETED_TTL,
            max_pending_per_owner: 1000,
            distributed_lock: DistributedLock::default(),
            uploaded_file_access: None,
        }
    }
}

/// `Uploader`.
pub struct Uploader {
    storage: Arc<dyn StorageInterface>,
    url_generator: Arc<dyn UploadUrlGeneratorInterface>,
    dispatcher: Arc<dyn EventDispatcherInterface>,
    options: UploaderOptions,
    config: UploaderConfig,
    lock_factory: LockFactory,
    uploaded_file_access: UploadedFileAccess,
}

impl Uploader {
    /// `DEFAULT_COMPLETED_TTL`, in seconds.
    pub const DEFAULT_COMPLETED_TTL: i64 = 86_400;
    /// `MAX_CHUNK_SIZE`, in bytes.
    pub const MAX_CHUNK_SIZE: i64 = 64 * 1024 * 1024;
    /// `INTEGRITY_ALGORITHMS`: the algorithms for the hash of a file.
    pub const INTEGRITY_ALGORITHMS: [&'static str; 3] = ["sha256", "sha384", "sha512"];
    /// `DEFAULT_MAX_SIZE`, in bytes.
    pub const DEFAULT_MAX_SIZE: i64 = 100 * 1024 * 1024;

    /// `new Uploader($storage, $urlGenerator, $dispatcher, …)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an option out of its range, and the
    /// lock store's error when the directory of the default store cannot be
    /// used.
    pub fn new(
        storage: Arc<dyn StorageInterface>,
        url_generator: Arc<dyn UploadUrlGeneratorInterface>,
        dispatcher: Arc<dyn EventDispatcherInterface>,
        options: UploaderOptions,
    ) -> Result<Self> {
        check_options(&options).map_err(Error::InvalidArgument)?;
        Ok(Self {
            uploaded_file_access: options
                .uploaded_file_access
                .clone()
                .unwrap_or_else(|| UploadedFileAccess::new(Arc::clone(&storage))),
            storage,
            url_generator,
            dispatcher,
            config: UploaderConfig {
                max_size: options.max_size,
                allowed_types: options.allowed_types.clone(),
                chunk_size: options.chunk_size,
                integrity_algorithm: options.integrity_algorithm.clone(),
                compression: options.compression_enabled,
            },
            lock_factory: lock_factory(options.lock_factory.clone())?,
            options,
        })
    }

    fn dispatch(&self, event: &mut dyn EventObject) -> Result<()> {
        self.dispatcher
            .dispatch(event, None)
            .map_err(Error::from_boxed)
    }

    /// Runs `operation` with the lock `name`.
    fn with_lock<T>(&self, name: &str, operation: impl FnOnce() -> Result<T>) -> Result<T> {
        if self.storage.is_distributed()
            && self.options.distributed_lock != DistributedLock::Guaranteed
        {
            return Err(Error::validation(
                "This distributed upload storage requires a configured shared lock.".to_owned(),
            ));
        }
        let lock = self.lock_factory.create_lock(name, DEFAULT_TTL, true);
        lock.acquire(true)?;
        let result = operation();
        lock.release()?;
        result
    }

    /// `acquireLifecycleLock($uploadId)`: one process at a time works on an
    /// upload. Most storages look for a chunk and then write it, so this
    /// lock also prevents two writes of the same chunk.
    fn with_lifecycle_lock<T>(
        &self,
        upload_id: &str,
        operation: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        self.with_lock(&format!("ux_upload_lifecycle_{upload_id}"), operation)
    }

    fn initialize_unlocked(
        &self,
        upload: NewUpload<'_>,
        context: &UploadContext,
    ) -> Result<PendingUpload> {
        let NewUpload {
            filename,
            file_size,
            mime_type,
            hash,
            hash_algorithm,
            policy,
            ..
        } = upload;
        let options = &self.options;
        if self.storage.count_pending_by_context(context)? >= options.max_pending_per_owner {
            return Err(Error::validation(format!(
                "Maximum number of {} pending uploads reached for this upload context.",
                options.max_pending_per_owner
            )));
        }
        if file_size <= 0 {
            return Err(Error::InvalidArgument(
                "File size must be greater than zero.".to_owned(),
            ));
        }
        if filename.is_empty() || mime_type.is_empty() || hash == Some("") {
            return Err(Error::InvalidArgument(
                "The file name, MIME type and hash cannot be empty.".to_owned(),
            ));
        }
        if options.max_size > 0 && file_size > options.max_size {
            return Err(Error::validation(format!(
                "File size {file_size} bytes exceeds maximum allowed size of {} bytes.",
                options.max_size
            )));
        }
        let hash_algorithm = hash_algorithm.unwrap_or("sha256");
        if hash.is_some() && hash_algorithm != options.integrity_algorithm {
            return Err(Error::validation(format!(
                "Hash algorithm \"{hash_algorithm}\" does not match configured integrity algorithm \"{}\".",
                options.integrity_algorithm
            )));
        }
        let pending = PendingUpload {
            upload_id: new_upload_id()?,
            filename: PhpString::from(filename.to_vec()),
            file_size,
            mime_type: PhpString::from(mime_type.to_vec()),
            total_chunks: (file_size - 1) / options.chunk_size + 1,
            chunk_size: options.chunk_size,
            compression: options.compression_enabled,
            parallel: options.parallel_chunks,
        };
        let metadata = php_array! {
            "filename" => pending.filename.clone(),
            "fileSize" => file_size,
            "mimeType" => pending.mime_type.clone(),
            "totalChunks" => pending.total_chunks,
            "createdAt" => time(),
            "uploader" => options.name.as_str(),
            "hash" => nullable(hash),
            "hashAlgorithm" => nullable(hash.and(Some(options.integrity_algorithm.as_str()))),
            "ownerId" => nullable(context.get_owner_id()),
            "tenantId" => nullable(context.get_tenant_id()),
            "field" => nullable(context.get_field_name()),
            "policyMaxSize" => policy.map_or(Value::Null, |policy| Value::Int(policy.max_size)),
            "policyAllowedTypes" => policy.map_or(Value::Null, |policy| {
                let types = policy.allowed_types.iter();
                Value::Array(PhpArray::list(types.map(|name| Value::from(name.as_str()))))
            }),
            "policyMaxFiles" => policy.map_or(Value::Null, |policy| Value::Int(policy.max_files)),
            "compression" => pending.compression,
            "parallel" => pending.parallel,
        };
        self.storage.initiate(&pending.upload_id, &metadata)?;
        let upload_url = self.url_generator.generate_upload_url(&pending.upload_id)?;
        self.dispatch(&mut UploadStartedEvent::new(
            pending.clone(),
            Some(upload_url),
        ))?;
        Ok(pending)
    }

    fn store_chunk_unlocked(
        &self,
        upload_id: &str,
        chunk_index: i64,
        chunk: ChunkData<'_>,
    ) -> Result<()> {
        let metadata = self.storage.get_metadata(upload_id)?.unwrap_or_default();
        let total_chunks = get_int(&metadata, "totalChunks").unwrap_or_default();
        if !(0..total_chunks).contains(&chunk_index) {
            return Err(Error::InvalidArgument(format!(
                "Chunk index {chunk_index} is out of range [0, {total_chunks})."
            )));
        }
        if get(&metadata, "completedPath").is_some() {
            return Err(Error::InvalidArgument(format!(
                "Upload \"{upload_id}\" is already completed."
            )));
        }
        let chunk_size = self.options.chunk_size;
        let decompressed;
        let data = if chunk.compressed {
            if !self.options.compression_enabled {
                return Err(Error::validation(format!(
                    "Chunk {chunk_index} is declared gzip-compressed but compression is not enabled for this uploader."
                )));
            }
            decompressed = gzip::decompress(chunk.data, chunk_index, chunk_size)?;
            &decompressed
        } else {
            chunk.data
        };
        let length = i64::try_from(data.len()).unwrap_or(i64::MAX);
        if length > chunk_size {
            return Err(gzip::too_large(chunk_index, length, chunk_size));
        }
        let file_size = get_int(&metadata, "fileSize").unwrap_or_default();
        let remaining = file_size - chunk_index * chunk_size;
        if length > remaining {
            return Err(Error::validation(format!(
                "Chunk {chunk_index} size of {length} bytes exceeds the expected size of {remaining} bytes."
            )));
        }
        let actual_digest = sha256(data);
        if chunk.digest.is_some_and(|digest| {
            !hash_equals(
                digest.to_ascii_lowercase().as_bytes(),
                actual_digest.as_bytes(),
            )
        }) {
            return Err(Error::validation(format!(
                "Integrity check failed for chunk {chunk_index}."
            )));
        }
        self.storage
            .store_chunk(upload_id, chunk_index, data, &actual_digest)?;
        let progress = progress(
            upload_id,
            self.storage.list_chunks(upload_id)?,
            total_chunks,
        );
        self.dispatch(&mut UploadProgressEvent::new(chunk_index, progress))
    }

    /// Completes the upload. The second value is the path of the assembled
    /// file for as long as no session can refer to it.
    fn complete_unlocked(
        &self,
        upload_id: &str,
        assembled_path: &mut Option<String>,
    ) -> Result<UploadedFile> {
        let Some(mut metadata) = self.storage.get_metadata(upload_id)? else {
            return Err(Error::InvalidArgument(format!(
                "Upload session \"{upload_id}\" does not exist."
            )));
        };
        if get_string(&metadata, "completedPath").is_some() {
            return self.uploaded_file_from_metadata(upload_id, &metadata);
        }
        let file_size = get_int(&metadata, "fileSize").unwrap_or_default();
        let expected_hash = get_text(&metadata, "hash");
        let hash_algorithm = if expected_hash.as_deref().unwrap_or_default().is_empty() {
            None
        } else {
            match get(&metadata, "hashAlgorithm") {
                None => Some("sha256".to_owned()),
                Some(Value::String(algorithm)) => Some(algorithm.to_string_lossy().into_owned()),
                Some(_) => {
                    return Err(Error::validation(
                        "Invalid file hash algorithm metadata.".to_owned(),
                    ));
                }
            }
        };
        let expires_at = time() + self.options.completed_ttl;
        let assembled =
            self.storage
                .assemble(upload_id, hash_algorithm.as_deref(), Some(expires_at))?;
        *assembled_path = Some(assembled.path.clone());
        assert_assembly_integrity(&assembled, file_size, expected_hash.as_deref())?;
        let created_at = get_int(&metadata, "createdAt").unwrap_or_else(time);
        let context = UploadContext::from_metadata(&metadata);
        let text = |key: &str, default: &str| {
            get_string(&metadata, key)
                .cloned()
                .unwrap_or_else(|| PhpString::from(default))
        };
        let upload = UploadedFile::new(UploadedFileArguments {
            id: upload_id.to_owned(),
            uploader: self.options.name.clone(),
            path: assembled.path,
            original_name: text("filename", "unknown"),
            mime_type: text("mimeType", "application/octet-stream"),
            size: file_size,
            created_at: at(created_at),
            expires_at: at(expires_at),
            checksum: expected_hash,
            checksum_algorithm: hash_algorithm,
            owner_id: context.owner_id,
            tenant_id: context.tenant_id,
            field_name: context.field_name,
            access: Some(self.uploaded_file_access.clone()),
        })?;
        let mut event = UploadAssembledEvent::new(upload, metadata.clone());
        self.dispatch(&mut event)?;
        let completed = event.get_upload().clone();
        for (key, value) in [
            ("completedPath", Value::from(completed.get_storage_path())),
            (
                "completedMimeType",
                Value::String(completed.get_mime_type().clone()),
            ),
            ("completedChecksum", nullable(completed.get_checksum())),
            (
                "completedChecksumAlgorithm",
                nullable(completed.get_checksum_algorithm()),
            ),
            ("expiresAt", Value::Int(expires_at)),
        ] {
            metadata.insert(key, value);
        }
        *assembled_path = None;
        self.storage.complete_session(upload_id, &metadata)?;
        Ok(completed)
    }

    /// What `completeUpload()` does after a failure.
    fn clean_up(&self, upload_id: &str, error: &Error, path: Option<&str>) -> Result<()> {
        // The next attempt makes a new file at another path, so this one is
        // kept only when the session can refer to it.
        if let Some(path) = path
            && self.storage.exists(path).unwrap_or_default()
        {
            // The failure of the completion is the one to report.
            drop(self.storage.delete(path));
        }
        if matches!(error, Error::Validation { .. }) {
            // A refusal is final. After another failure, of the storage or
            // of a listener, the session stays, so that the client can
            // complete again without a new transfer.
            self.storage.abort(upload_id)?;
        }
        self.dispatch(&mut UploadFailedEvent::new(upload_id, error.clone()))
    }

    fn uploaded_file_from_metadata(
        &self,
        upload_id: &str,
        metadata: &PhpArray,
    ) -> Result<UploadedFile> {
        for key in [
            "completedPath",
            "filename",
            "fileSize",
            "createdAt",
            "expiresAt",
        ] {
            if get(metadata, key).is_none() {
                return Err(Error::validation(format!(
                    "Completed upload metadata \"{key}\" is missing."
                )));
            }
        }
        let invalid =
            |what: &str| Error::validation(format!("Invalid completed upload {what} metadata."));
        let int = |key: &str, what: &str| get_int(metadata, key).ok_or_else(|| invalid(what));
        let context = UploadContext::from_metadata(metadata);
        UploadedFile::new(UploadedFileArguments {
            id: upload_id.to_owned(),
            uploader: get_text(metadata, "uploader").unwrap_or_else(|| self.options.name.clone()),
            path: get_text(metadata, "completedPath").ok_or_else(|| invalid("path"))?,
            original_name: get_string(metadata, "filename")
                .cloned()
                .ok_or_else(|| invalid("filename"))?,
            mime_type: get_string(metadata, "completedMimeType")
                .or_else(|| get_string(metadata, "mimeType"))
                .cloned()
                .unwrap_or_else(|| PhpString::from("application/octet-stream")),
            size: int("fileSize", "size")?,
            created_at: at(int("createdAt", "creation")?),
            expires_at: at(int("expiresAt", "expiry")?),
            checksum: get_text(metadata, "completedChecksum"),
            checksum_algorithm: get_text(metadata, "completedChecksumAlgorithm"),
            owner_id: context.owner_id,
            tenant_id: context.tenant_id,
            field_name: context.field_name,
            access: Some(self.uploaded_file_access.clone()),
        })
    }
}

fn check_options(options: &UploaderOptions) -> StdResult<(), String> {
    let problem = if options.name.is_empty() {
        "The uploader name cannot be empty.".to_owned()
    } else if !(1..=Uploader::MAX_CHUNK_SIZE).contains(&options.chunk_size) {
        format!(
            "The chunk size must be between 1 and {} bytes.",
            Uploader::MAX_CHUNK_SIZE
        )
    } else if !(1..=10).contains(&options.parallel_chunks) {
        "The number of parallel chunks must be between 1 and 10.".to_owned()
    } else if options.max_size < 0 {
        "The maximum upload size cannot be negative.".to_owned()
    } else if options.completed_ttl < 60 {
        "The completed upload TTL must be at least 60 seconds.".to_owned()
    } else if options.max_pending_per_owner < 1 {
        "The pending upload quota must be greater than zero.".to_owned()
    } else if !Uploader::INTEGRITY_ALGORITHMS.contains(&options.integrity_algorithm.as_str()) {
        format!(
            "Unsupported integrity algorithm \"{}\".",
            options.integrity_algorithm
        )
    } else {
        return Ok(());
    };
    Err(problem)
}

/// `bin2hex(random_bytes(16))`.
fn new_upload_id() -> Result<String> {
    let bytes: [u8; 16] = random_array()?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}

fn assert_assembly_integrity(
    assembled: &AssembledUpload,
    expected_size: i64,
    expected_hash: Option<&str>,
) -> Result<()> {
    if assembled.size != expected_size {
        return Err(Error::validation(format!(
            "Assembled file size {} bytes does not match declared file size of {expected_size} bytes.",
            assembled.size
        )));
    }
    let Some(expected) = expected_hash.filter(|hash| !hash.is_empty()) else {
        return Ok(());
    };
    let lower = expected.to_ascii_lowercase();
    let actual = assembled.hash.as_deref();
    if actual.is_some_and(|actual| hash_equals(lower.as_bytes(), actual.as_bytes())) {
        return Ok(());
    }
    Err(Error::validation(format!(
        "File integrity check failed: expected hash \"{expected}\", got \"{}\".",
        actual.unwrap_or("none")
    )))
}

fn progress(upload_id: &str, chunk_indices: Vec<i64>, total_chunks: i64) -> UploadProgress {
    let stored_chunks = i64::try_from(chunk_indices.len()).unwrap_or(i64::MAX);
    UploadProgress {
        upload_id: upload_id.to_owned(),
        stored_chunks,
        total_chunks,
        percent_complete: percent_complete(stored_chunks, total_chunks),
        chunk_indices,
    }
}

/// `(int) round(($storedChunks / $totalChunks) * 100)`.
const fn percent_complete(stored_chunks: i64, total_chunks: i64) -> i64 {
    if total_chunks == 0 {
        return 0;
    }
    (stored_chunks * 200 + total_chunks) / (total_chunks * 2)
}

impl UploaderInterface for Uploader {
    fn get_name(&self) -> &str {
        &self.options.name
    }

    fn get_config(&self) -> &UploaderConfig {
        &self.config
    }

    fn initialize_upload(&self, upload: NewUpload<'_>) -> Result<PendingUpload> {
        let context = upload.context.cloned().unwrap_or_default();
        let key = sha256(format!("{}\0{}", self.options.name, context.fingerprint()).as_bytes());
        self.with_lock(&format!("ux_upload_quota_{key}"), || {
            self.initialize_unlocked(upload, &context)
        })
    }

    fn upload_direct(&self, upload: NewUpload<'_>, data: ChunkData<'_>) -> Result<UploadedFile> {
        if upload.file_size > self.options.chunk_size {
            return Err(Error::validation(format!(
                "Direct upload size {} bytes exceeds the single-request limit of {} bytes.",
                upload.file_size, self.options.chunk_size
            )));
        }
        let pending = self.initialize_upload(upload)?;
        let upload_id = &pending.upload_id;
        self.store_chunk(upload_id, 0, data)
            .and_then(|()| self.complete_upload(upload_id))
            .inspect_err(|_| {
                // The failure of the upload is the one to report.
                drop(self.cancel_upload(upload_id));
            })
    }

    fn store_chunk(&self, upload_id: &str, chunk_index: i64, chunk: ChunkData<'_>) -> Result<()> {
        self.with_lifecycle_lock(upload_id, || {
            self.store_chunk_unlocked(upload_id, chunk_index, chunk)
        })
    }

    fn complete_upload(&self, upload_id: &str) -> Result<UploadedFile> {
        self.with_lifecycle_lock(upload_id, || {
            let mut path = None;
            self.complete_unlocked(upload_id, &mut path)
                .or_else(|error| {
                    self.clean_up(upload_id, &error, path.as_deref())?;
                    Err(error)
                })
        })
    }

    fn cancel_upload(&self, upload_id: &str) -> Result<()> {
        self.with_lifecycle_lock(upload_id, || {
            let is_completed = self
                .storage
                .get_metadata(upload_id)?
                .is_some_and(|metadata| {
                    metadata
                        .get(&Key::from("completedPath"))
                        .is_some_and(|path| !path.is_null())
                });
            if is_completed {
                return Ok(());
            }
            self.storage.abort(upload_id)
        })
    }

    fn get_progress(&self, upload_id: &str) -> Result<UploadProgress> {
        let mut chunks = self.storage.list_chunks(upload_id)?;
        let metadata = self.storage.get_metadata(upload_id)?.unwrap_or_default();
        let total_chunks = get_int(&metadata, "totalChunks").unwrap_or_default();
        // A client that lost the response to its completion can then
        // complete again and send no chunk.
        if get(&metadata, "completedPath").is_some() && total_chunks > 0 {
            chunks = (0..total_chunks).collect();
        }
        Ok(progress(upload_id, chunks, total_chunks))
    }
}

impl fmt::Debug for Uploader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Uploader")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}
