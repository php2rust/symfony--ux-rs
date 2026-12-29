//! Port of `FlysystemStorage`: files in a filesystem of league/flysystem.
//!
//! `storage: flysystem` and `flysystem_service` in the configuration select
//! it. The service is never found by its type, because an application can
//! have several filesystems.
//!
//! Upstream: symfony/ux-upload src/Storage/FlysystemStorage.php

use std::fmt;
use std::result::Result as StdResult;
use std::sync::Arc;

use php_value::PhpArray;
use php_value::clock::time;
use php_value::stream::{Resource, fclose, rewind, stream_get_contents};
use symfony_filesystem::php::{mkdir_recursive, sys_get_temp_dir, tempnam, unlink};
use symfony_finder::fs::is_dir;
use symfony_lock::lock_factory::LockFactory;

use super::abstract_storage::{
    Assembly, CompletedPrefix, Prune, assert_session_exists, assert_upload_id, decode_metadata,
    different_content, is_expired_completed_file, lock_factory, metadata_to_prune, pending_key,
    session_to_assemble, with_prune_lock,
};
use super::flysystem::{FilesystemError, FilesystemOperator};
use super::{
    AssembledUpload, ChunkWriteResult, Content, PrunableStorageInterface, StorageInterface,
};
use crate::exception::{Error, Result};
use crate::php::{fopen, get_int, hash_equals, intval, json_encode, sha256};
use crate::security::UploadContext;

const TEMP_DIR: &str = ".tmp";
const PENDING_DIR: &str = ".tmp/.pending";

/// `FlysystemStorage`.
pub struct FlysystemStorage {
    filesystem: Arc<dyn FilesystemOperator>,
    assembly_temp_dir: Option<String>,
    completed_prefix: CompletedPrefix,
    lock_factory: LockFactory,
}

/// An error on the way through a method that wraps the exceptions of the
/// filesystem, and only these.
enum Failure {
    Filesystem(FilesystemError),
    Other(Error),
}

impl From<FilesystemError> for Failure {
    fn from(error: FilesystemError) -> Self {
        Self::Filesystem(error)
    }
}

impl<E: Into<Error> + NotFilesystem> From<E> for Failure {
    fn from(error: E) -> Self {
        Self::Other(error.into())
    }
}

/// The errors that no filesystem throws.
trait NotFilesystem {}

impl NotFilesystem for Error {}
impl NotFilesystem for php_value::Thrown {}

impl Failure {
    /// `catch (FilesystemException $exception) { throw new
    /// StorageException($message, 0, $exception); }`.
    fn wrap(self, message: impl FnOnce() -> String) -> Error {
        match self {
            Self::Filesystem(FilesystemError::Filesystem(exception)) => {
                Error::storage_with(message(), Arc::new(exception))
            }
            Self::Filesystem(error) => error.into(),
            Self::Other(error) => error,
        }
    }
}

type Attempt<T> = StdResult<T, Failure>;

impl FlysystemStorage {
    /// `new FlysystemStorage($filesystem, $assemblyTempDir,
    /// $completedPrefix, $lockFactory)`; `None` is the default of a
    /// parameter.
    ///
    /// # Errors
    ///
    /// As [`CompletedPrefix::new()`], and the lock store's error when the
    /// directory of the default store cannot be used.
    pub fn new(
        filesystem: Arc<dyn FilesystemOperator>,
        assembly_temp_dir: Option<&str>,
        completed_prefix: Option<&str>,
        factory: Option<LockFactory>,
    ) -> Result<Self> {
        Ok(Self {
            filesystem,
            assembly_temp_dir: assembly_temp_dir.map(ToOwned::to_owned),
            completed_prefix: CompletedPrefix::new(completed_prefix)?,
            lock_factory: lock_factory(factory)?,
        })
    }

    fn write_chunk(
        &self,
        path: &str,
        index: i64,
        data: &[u8],
        digest: &str,
    ) -> Attempt<ChunkWriteResult> {
        if self.filesystem.file_exists(path)? {
            let stream = self.filesystem.read_stream(path)?;
            let existing = stream_get_contents(&stream, None, -1);
            fclose(&stream)?;
            let existing = existing?.unwrap_or_default();
            if hash_equals(sha256(existing.as_bytes()).as_bytes(), digest.as_bytes()) {
                return Ok(ChunkWriteResult::AlreadyPresent);
            }
            return Err(different_content(index).into());
        }
        self.filesystem.write(path, data)?;
        Ok(ChunkWriteResult::Stored)
    }

    fn assemble_from_metadata(
        &self,
        upload_id: &str,
        metadata: &PhpArray,
        expires_at: i64,
        hash_algorithm: Option<&str>,
    ) -> Attempt<AssembledUpload> {
        let upload_dir = upload_dir(upload_id)?;
        let final_path = self
            .completed_prefix
            .generate_path(upload_id, metadata, expires_at);
        if self.filesystem.file_exists(&final_path)? {
            // The session is completed only after the validation. A file that
            // is here before that can be a part of one, after a crash.
            self.filesystem.delete(&final_path)?;
        }
        let temporary = TemporaryFile::new(self.assembly_temp_dir.as_deref())?;
        let assembled = self.publish(
            &temporary,
            &upload_dir,
            metadata,
            &final_path,
            hash_algorithm,
        );
        if assembled.is_err() {
            // The failure of the assembly is the one to report.
            drop(self.filesystem.delete(&final_path));
        }
        assembled
    }

    fn publish(
        &self,
        temporary: &TemporaryFile,
        upload_dir: &str,
        metadata: &PhpArray,
        final_path: &str,
        hash_algorithm: Option<&str>,
    ) -> Attempt<AssembledUpload> {
        let mut assembly = Assembly::new(
            &temporary.stream,
            "Cannot write Flysystem assembly file.",
            hash_algorithm,
        )?;
        for index in 0..get_int(metadata, "totalChunks").unwrap_or_default() {
            let path = format!("{upload_dir}/chunk_{index}");
            if !self.filesystem.file_exists(&path)? {
                return Err(Error::storage(format!("Missing chunk: {index}")).into());
            }
            assembly.add(index, &self.filesystem.read_stream(&path)?)?;
        }
        rewind(&temporary.stream)?;
        self.filesystem
            .write_stream(final_path, &temporary.stream)?;
        Ok(assembly.finish(final_path.to_owned()))
    }

    fn prune_completed_files(&self) -> Result<()> {
        let prefix = self.completed_prefix.trimmed();
        if !self.filesystem.directory_exists(prefix)? {
            return Ok(());
        }
        for item in self.filesystem.list_contents(prefix, false)? {
            if item.is_file() && is_expired_completed_file(item.name()) {
                self.filesystem.delete(item.path())?;
            }
        }
        Ok(())
    }

    fn prune_session(&self, directory: &str, upload_id: &str, cutoff: i64) -> Result<()> {
        let metadata_path = format!("{directory}/metadata.json");
        if !self.filesystem.file_exists(&metadata_path)? {
            return self.abort(upload_id);
        }
        let pruned = self
            .filesystem
            .read(&metadata_path)
            .map_err(Error::from)
            .and_then(|json| metadata_to_prune(&json))
            .and_then(|metadata| Prune::of(&metadata, cutoff).run(self, upload_id));
        pruned.or_else(|_| self.abort(upload_id))
    }

    /// Removes the markers of the sessions that are gone. A crash between
    /// the two writes would count in the quota of a context for ever.
    fn prune_pending_markers(&self) -> Result<()> {
        if !self.filesystem.directory_exists(PENDING_DIR)? {
            return Ok(());
        }
        for item in self.filesystem.list_contents(PENDING_DIR, true)? {
            if item.is_file()
                && !self
                    .filesystem
                    .directory_exists(&upload_dir(item.name())?)?
            {
                self.filesystem.delete(item.path())?;
            }
        }
        Ok(())
    }
}

fn upload_dir(upload_id: &str) -> Result<String> {
    Ok(format!("{TEMP_DIR}/{}", assert_upload_id(upload_id)?))
}

fn pending_marker(upload_id: &str, metadata: &PhpArray) -> String {
    format!("{PENDING_DIR}/{}/{upload_id}", pending_key(metadata))
}

/// The number of a path that ends in `chunk_<number>`.
fn chunk_index(path: &str) -> Option<i64> {
    let digits = path.rsplit_once("chunk_")?.1;
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| intval(digits.as_bytes()))
}

/// The local file that takes the chunks before the upload to the
/// filesystem.
struct TemporaryFile {
    path: Vec<u8>,
    stream: Resource,
}

impl TemporaryFile {
    fn new(directory: Option<&str>) -> Result<Self> {
        let directory =
            directory.map_or_else(sys_get_temp_dir, |directory| directory.as_bytes().to_vec());
        if !is_dir(&directory) && !mkdir_recursive(&directory, 0o777).value && !is_dir(&directory) {
            return Err(Error::storage(format!(
                "Cannot create Flysystem assembly directory \"{}\".",
                String::from_utf8_lossy(&directory)
            )));
        }
        let Some(path) = tempnam(&directory, b"ux-upload-").value else {
            return Err(Error::storage(
                "Cannot create temporary file for Flysystem assembly.",
            ));
        };
        let Some(stream) = fopen(&path, "w+") else {
            unlink(&path);
            return Err(Error::storage(
                "Cannot open temporary file for Flysystem assembly.",
            ));
        };
        Ok(Self { path, stream })
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        // The filesystem can have closed the stream already.
        drop(fclose(&self.stream));
        unlink(&self.path);
    }
}

impl StorageInterface for FlysystemStorage {
    fn write(&self, path: &str, content: Content) -> Result<()> {
        match content {
            Content::Bytes(bytes) => self.filesystem.write(path, &bytes),
            Content::Stream(stream) => self.filesystem.write_stream(path, &stream),
        }
        .map_err(|error| Failure::from(error).wrap(|| format!("Cannot write file \"{path}\".")))
    }

    fn read(&self, path: &str) -> Result<Content> {
        self.filesystem
            .read_stream(path)
            .map(Content::Stream)
            .map_err(|error| {
                Failure::from(error).wrap(|| format!("File \"{path}\" not found or not readable."))
            })
    }

    fn delete(&self, path: &str) -> Result<()> {
        let delete = || {
            if self.filesystem.file_exists(path)? {
                self.filesystem.delete(path)?;
            }
            Ok(())
        };
        delete().map_err(|error: Failure| error.wrap(|| format!("Cannot delete file \"{path}\".")))
    }

    fn exists(&self, path: &str) -> Result<bool> {
        Ok(self.filesystem.file_exists(path)?)
    }

    fn initiate(&self, upload_id: &str, metadata: &PhpArray) -> Result<()> {
        let upload_dir = upload_dir(upload_id)?;
        let initiate = || {
            self.filesystem.write(
                &format!("{upload_dir}/metadata.json"),
                &json_encode(metadata)?,
            )?;
            Ok(self
                .filesystem
                .write(&pending_marker(upload_id, metadata), b"")?)
        };
        initiate().map_err(|error: Failure| {
            error.wrap(|| format!("Cannot initiate upload session \"{upload_id}\"."))
        })
    }

    fn store_chunk(
        &self,
        upload_id: &str,
        index: i64,
        data: &[u8],
        digest: &str,
    ) -> Result<ChunkWriteResult> {
        assert_session_exists(self, upload_id)?;
        let path = format!("{}/chunk_{index}", upload_dir(upload_id)?);
        self.write_chunk(&path, index, data, digest)
            .map_err(|error| error.wrap(|| format!("Cannot store chunk {index}.")))
    }

    fn list_chunks(&self, upload_id: &str) -> Result<Vec<i64>> {
        if self.get_metadata(upload_id)?.is_none() {
            return Ok(Vec::new());
        }
        let items = self
            .filesystem
            .list_contents(&upload_dir(upload_id)?, false)?;
        let mut indices: Vec<i64> = items
            .iter()
            .filter_map(|item| chunk_index(item.path()))
            .collect();
        indices.sort_unstable();
        Ok(indices)
    }

    fn get_metadata(&self, upload_id: &str) -> Result<Option<PhpArray>> {
        let path = format!("{}/metadata.json", upload_dir(upload_id)?);
        let read = || {
            Ok(if self.filesystem.file_exists(&path)? {
                Some(self.filesystem.read(&path)?)
            } else {
                None
            })
        };
        let json = read().map_err(|error: Failure| {
            error.wrap(|| format!("Cannot read upload metadata for \"{upload_id}\"."))
        })?;
        json.map(|json| decode_metadata(upload_id, &json))
            .transpose()
    }

    fn assemble(
        &self,
        upload_id: &str,
        hash_algorithm: Option<&str>,
        expires_at: Option<i64>,
    ) -> Result<AssembledUpload> {
        let (metadata, expires_at) = session_to_assemble(self, upload_id, expires_at)?;
        self.assemble_from_metadata(upload_id, &metadata, expires_at, hash_algorithm)
            .map_err(|error| error.wrap(|| format!("Cannot assemble upload \"{upload_id}\".")))
    }

    fn complete_session(&self, upload_id: &str, metadata: &PhpArray) -> Result<()> {
        let upload_dir = upload_dir(upload_id)?;
        for item in self.filesystem.list_contents(&upload_dir, false)? {
            if item.is_file()
                && item.name().starts_with("chunk_")
                && chunk_index(item.path()).is_some()
            {
                self.filesystem.delete(item.path())?;
            }
        }
        self.filesystem.write(
            &format!("{upload_dir}/metadata.json"),
            &json_encode(metadata)?,
        )?;
        Ok(self
            .filesystem
            .delete(&pending_marker(upload_id, metadata))?)
    }

    fn abort(&self, upload_id: &str) -> Result<()> {
        self.filesystem.delete_directory(&upload_dir(upload_id)?)?;
        // The context is not known here, so the marker must be found.
        if !self.filesystem.directory_exists(PENDING_DIR)? {
            return Ok(());
        }
        for item in self.filesystem.list_contents(PENDING_DIR, true)? {
            if item.is_file() && item.name() == upload_id {
                self.filesystem.delete(item.path())?;
            }
        }
        Ok(())
    }

    fn count_pending_by_context(&self, context: &UploadContext) -> Result<i64> {
        let directory = format!("{PENDING_DIR}/{}", context.fingerprint());
        if !self.filesystem.directory_exists(&directory)? {
            return Ok(0);
        }
        let items = self.filesystem.list_contents(&directory, false)?;
        let count = items.iter().filter(|item| item.is_file()).count();
        Ok(i64::try_from(count).unwrap_or(i64::MAX))
    }

    fn is_distributed(&self) -> bool {
        true
    }
}

impl PrunableStorageInterface for FlysystemStorage {
    fn prune(&self, max_age: i64) -> Result<()> {
        if !self.filesystem.directory_exists(TEMP_DIR)? {
            return Ok(());
        }
        self.prune_completed_files()?;
        let cutoff = time() - max_age;
        for item in self.filesystem.list_contents(TEMP_DIR, false)? {
            if !item.is_dir()
                || item.path() == self.completed_prefix.trimmed()
                || item.path() == PENDING_DIR
            {
                continue;
            }
            with_prune_lock(&self.lock_factory, item.name(), || {
                self.prune_session(item.path(), item.name(), cutoff)
            })?;
        }
        self.prune_pending_markers()
    }
}

impl fmt::Debug for FlysystemStorage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlysystemStorage")
            .field("assembly_temp_dir", &self.assembly_temp_dir)
            .field("completed_prefix", &self.completed_prefix)
            .finish_non_exhaustive()
    }
}
