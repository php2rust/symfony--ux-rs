//! Port of `UploaderTest`. The test that replaces a native PHP function has
//! no counterpart.
//!
//! Upstream: symfony/ux-upload tests/UploaderTest.php

use std::collections::HashSet;
use std::io::Write as _;
use std::result::Result as StdResult;
use std::sync::{Arc, Mutex};

use flate2::Compression;
use flate2::write::GzEncoder;
use php_value::clock::time;
use php_value::compare::loose_equals;
use php_value::random::random_bytes;
use php_value::{Key, PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};
use symfony_ux_upload::event::UploadAssembledEvent;
use symfony_ux_upload::exception::{Error, Result};
use symfony_ux_upload::policy::UploadPolicy;
use symfony_ux_upload::security::UploadContext;
use symfony_ux_upload::storage::{
    FlysystemStorage, InMemoryStorage, LocalStorage, StorageInterface,
};
use symfony_ux_upload::upload::PendingUpload;
use symfony_ux_upload::uploader::{DistributedLock, Uploader, UploaderOptions};
use symfony_ux_upload::uploader_interface::{
    ChunkData, NewUpload, UploaderConfig, UploaderInterface as _,
};

use crate::helpers::filesystem::{LocalFilesystem, StubFilesystem};
use crate::helpers::{
    StubStorage, StubUploadUrlGenerator, assert_exception, bytes, contents, hash,
};

const UPLOAD_ASSEMBLED_EVENT: &str = "Symfony\\UX\\Upload\\Event\\UploadAssembledEvent";

const MEGABYTE: i64 = 1024 * 1024;

/// `new Uploader($storage, …)`.
fn uploader_of(
    storage: Arc<dyn StorageInterface>,
    dispatcher: Arc<dyn EventDispatcherInterface>,
    options: UploaderOptions,
) -> Result<Uploader> {
    let url_generator = Arc::new(StubUploadUrlGenerator("http://example.com/upload/123"));
    Uploader::new(storage, url_generator, dispatcher, options)
}

/// `$this->uploader` and `$this->storage`.
struct Fixture {
    uploader: Uploader,
    storage: Arc<InMemoryStorage>,
}

#[fixture]
fn fixture() -> Fixture {
    Fixture::new(UploaderOptions {
        chunk_size: 5 * MEGABYTE,
        parallel_chunks: 3,
        compression_enabled: true,
        ..UploaderOptions::default()
    })
}

impl Fixture {
    fn new(options: UploaderOptions) -> Self {
        Self::with_dispatcher(EventDispatcher::new(), options)
    }

    fn with_dispatcher(dispatcher: EventDispatcher, options: UploaderOptions) -> Self {
        let storage = Arc::new(InMemoryStorage::new(None).unwrap());
        let shared = Arc::<InMemoryStorage>::clone(&storage);
        Self {
            uploader: uploader_of(shared, Arc::new(dispatcher), options).unwrap(),
            storage,
        }
    }

    fn with_chunk_size(chunk_size: i64) -> Self {
        Self::new(UploaderOptions {
            chunk_size,
            compression_enabled: true,
            ..UploaderOptions::default()
        })
    }

    /// `$uploader->initializeUpload($filename, $fileSize, 'text/plain')`.
    fn initialize(&self, filename: &str, file_size: i64) -> PendingUpload {
        initialize(&self.uploader, new_upload(filename, file_size)).unwrap()
    }

    /// `$uploader->storeChunk($uploadId, $index, $data)`.
    fn store_chunk(&self, upload_id: &str, index: i64, data: &[u8]) -> Result<()> {
        let chunk = ChunkData::new(data);
        self.uploader.store_chunk(upload_id, index, chunk)
    }

    /// The bytes of a file of the storage.
    fn read(&self, path: &str) -> Vec<u8> {
        bytes(self.storage.read(path).unwrap())
    }

    fn metadata(&self, upload_id: &str) -> Option<PhpArray> {
        self.storage.get_metadata(upload_id).unwrap()
    }

    fn chunks(&self, upload_id: &str) -> Vec<i64> {
        self.storage.list_chunks(upload_id).unwrap()
    }
}

/// The arguments of `initializeUpload()` for a text file.
fn new_upload(filename: &str, file_size: i64) -> NewUpload<'_> {
    NewUpload {
        filename: filename.as_bytes(),
        file_size,
        mime_type: b"text/plain",
        ..NewUpload::default()
    }
}

fn initialize(uploader: &Uploader, upload: NewUpload<'_>) -> Result<PendingUpload> {
    uploader.initialize_upload(upload)
}

/// `gzencode($data)`.
fn gzencode(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

/// `$data` with `compressed: true`.
const fn compressed(data: &[u8]) -> ChunkData<'_> {
    ChunkData {
        data,
        digest: None,
        compressed: true,
    }
}

const NO_CHUNKS: [i64; 0] = [];

#[rstest]
fn testInitializeUpload(fixture: Fixture) {
    let result = fixture.initialize("test.txt", 1000);

    assert_ne!(result.upload_id, "");
    assert_eq!(result.filename, "test.txt");
    assert_eq!(result.file_size, 1000);
    assert_eq!(result.mime_type, "text/plain");
    assert_eq!(result.total_chunks, 1);
    assert_eq!(result.chunk_size, 5 * MEGABYTE);
    assert!(result.compression);
    assert_eq!(result.parallel, 3);
}

#[rstest]
fn testDirectUploadCompletesWithExactBytesAndMetadata(fixture: Fixture) {
    let content = b"direct upload\0bytes";
    let digest = hash("sha256", content);
    let context = UploadContext::new(Some("owner-1"), Some("tenant-1"), Some("profile.document"));
    let policy = UploadPolicy {
        uploader: "default".to_owned(),
        max_size: 1024,
        allowed_types: vec!["text/plain".to_owned()],
        max_files: 1,
        expires_at: time() + 60,
        field_name: Some("profile.document".to_owned()),
    };
    let size = i64::try_from(content.len()).unwrap();

    let upload = NewUpload {
        hash: Some(&digest),
        hash_algorithm: Some("sha256"),
        context: Some(&context),
        policy: Some(&policy),
        ..new_upload("document.txt", size)
    };
    let data = ChunkData {
        digest: Some(&digest),
        ..ChunkData::new(content)
    };
    let completed = fixture.uploader.upload_direct(upload, data).unwrap();

    assert_eq!(completed.get_client_original_name(), "document.txt");
    assert_eq!(completed.get_mime_type(), "text/plain");
    assert_eq!(completed.get_size(), size);
    assert_eq!(completed.get_checksum(), Some(&*digest));
    assert_eq!(completed.get_owner_id(), Some("owner-1"));
    assert_eq!(completed.get_tenant_id(), Some("tenant-1"));
    assert_eq!(completed.get_field_name(), Some("profile.document"));
    assert_eq!(fixture.read(completed.get_storage_path()), content);
}

#[rstest]
fn testDirectUploadDecompressesBeforeDigestAndCompletion(fixture: Fixture) {
    let content = "compressible data ".repeat(20).into_bytes();
    let encoded = gzencode(&content);
    let digest = hash("sha256", &content);

    let upload = new_upload("compressed.txt", i64::try_from(content.len()).unwrap());
    let data = ChunkData {
        digest: Some(&digest),
        ..compressed(&encoded)
    };
    let completed = fixture.uploader.upload_direct(upload, data).unwrap();

    assert_eq!(fixture.read(completed.get_storage_path()), content);
}

/// `createMock(EventDispatcherInterface::class)` that expects no event.
struct NoEvent;

impl EventDispatcherInterface for NoEvent {
    fn dispatch(
        &self,
        _event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> StdResult<(), Throwable> {
        panic!("no event is expected")
    }
}

#[rstest]
fn testDirectUploadRejectsOversizeBeforeCreatingSession() {
    let storage = Arc::new(InMemoryStorage::new(None).unwrap());
    let options = UploaderOptions {
        chunk_size: 4,
        ..UploaderOptions::default()
    };
    let uploader = uploader_of(storage, Arc::new(NoEvent), options).unwrap();

    let completed = uploader.upload_direct(new_upload("large.txt", 5), ChunkData::new(b"12345"));
    let message = "exceeds the single-request limit";
    assert_exception(completed, "ValidationException", message);
}

/// `throw new \RuntimeException('scanner unavailable')`.
fn scanner_unavailable() -> Error {
    Error::thrown("RuntimeException", "scanner unavailable")
}

#[track_caller]
fn assert_scanner_unavailable<T>(result: Result<T>) {
    let error = result.err().expect("an exception");
    assert_eq!(error.class(), Some("RuntimeException"));
    assert_eq!(error.message(), "scanner unavailable");
}

#[rstest]
fn testDirectUploadCleansNonResumableSessionAfterFailure() {
    let dispatcher = EventDispatcher::new();
    let listener = Listener::closure(|_, _, _| Err(scanner_unavailable().into()));
    dispatcher
        .add_listener(UPLOAD_ASSEMBLED_EVENT, listener, 0)
        .unwrap();
    let fixture = Fixture::with_dispatcher(dispatcher, UploaderOptions::default());

    let upload = new_upload("failed.txt", 4);
    let completed = fixture
        .uploader
        .upload_direct(upload, ChunkData::new(b"data"));

    assert_scanner_unavailable(completed);
    let context = UploadContext::default();
    let pending = fixture.storage.count_pending_by_context(&context);
    assert_eq!(pending.unwrap(), 0);
}

#[rstest]
fn testDirectUploadPreservesOriginalFailureWhenCleanupAlsoFails() {
    let storage = StubStorage {
        metadata: Some(Box::new(|_| {
            Ok(Some(php_array! {
                "filename" => "failed.txt",
                "fileSize" => 4,
                "mimeType" => "text/plain",
                "totalChunks" => 1,
            }))
        })),
        failures: vec![("abort", "cleanup failed")],
        ..StubStorage::default()
    };
    let dispatcher = Arc::new(EventDispatcher::new());
    let uploader = uploader_of(Arc::new(storage), dispatcher, UploaderOptions::default()).unwrap();

    let digest = hash("sha256", b"different");
    let data = ChunkData {
        digest: Some(&digest),
        ..ChunkData::new(b"data")
    };
    let completed = uploader.upload_direct(new_upload("failed.txt", 4), data);
    let message = "Integrity check failed for chunk 0.";
    assert_exception(completed, "ValidationException", message);
}

#[rstest]
fn testDirectUploadProducesExactBytesWithLocalAndFlysystemStorage() {
    let directory = tempfile::tempdir().unwrap();
    let path = |name| directory.path().join(name).to_str().unwrap().to_owned();
    let local = LocalStorage::new(path("local/files"), path("local/pending"), None, None);
    let filesystem = Arc::new(LocalFilesystem(directory.path().join("flysystem")));
    let assembly = path("assembly");
    let flysystem = FlysystemStorage::new(filesystem, Some(&assembly), None, None);
    let storages: [(Arc<dyn StorageInterface>, _); 2] = [
        (Arc::new(local.unwrap()), DistributedLock::Unknown),
        (Arc::new(flysystem.unwrap()), DistributedLock::Guaranteed),
    ];

    for (storage, distributed_lock) in storages {
        let options = UploaderOptions {
            distributed_lock,
            ..UploaderOptions::default()
        };
        let uploader = uploader_of(storage, Arc::new(EventDispatcher::new()), options).unwrap();
        let content = random_bytes(1024).unwrap();
        let digest = hash("sha256", &content);

        let upload = NewUpload {
            mime_type: b"application/octet-stream",
            hash: Some(&digest),
            ..new_upload("bytes.bin", 1024)
        };
        let data = ChunkData {
            digest: Some(&digest),
            ..ChunkData::new(&content)
        };
        let completed = uploader.upload_direct(upload, data).unwrap();

        assert_eq!(contents(&completed.open_stream().unwrap()), content);
    }
}

#[rstest]
fn testRejectsExcessiveChunkSizeAtRuntime() {
    let options = UploaderOptions {
        chunk_size: Uploader::MAX_CHUNK_SIZE + 1,
        ..UploaderOptions::default()
    };
    let storage = Arc::new(StubStorage::default());
    let uploader = uploader_of(storage, Arc::new(EventDispatcher::new()), options);

    let message = "chunk size must be between";
    assert_exception(uploader, "InvalidArgumentException", message);
}

#[rstest]
#[case(UploaderOptions { name: String::new(), ..Default::default() })]
#[case(UploaderOptions { parallel_chunks: 0, ..Default::default() })]
#[case(UploaderOptions { max_size: -1, ..Default::default() })]
#[case(UploaderOptions { completed_ttl: 59, ..Default::default() })]
#[case(UploaderOptions { max_pending_per_owner: 0, ..Default::default() })]
#[case(UploaderOptions { integrity_algorithm: "md5".to_owned(), ..Default::default() })]
fn testRejectsInvalidConstructorConfiguration(#[case] options: UploaderOptions) {
    let storage = Arc::new(StubStorage::default());
    let uploader = uploader_of(storage, Arc::new(EventDispatcher::new()), options);
    assert_exception(uploader, "InvalidArgumentException", "");
}

#[rstest]
fn testInitializeRejectsMismatchedHashAlgorithm(fixture: Fixture) {
    let hash = hash("sha512", b"data");
    let upload = NewUpload {
        hash: Some(&hash),
        hash_algorithm: Some("sha512"),
        ..new_upload("test.txt", 4)
    };
    let message = "does not match configured integrity algorithm";
    assert_exception(
        initialize(&fixture.uploader, upload),
        "ValidationException",
        message,
    );
}

#[rstest]
fn testDistributedStorageRequiresSharedLockGuarantee() {
    let filesystem = Arc::new(StubFilesystem::default());
    let storage = Arc::new(FlysystemStorage::new(filesystem, None, None, None).unwrap());
    let dispatcher = Arc::new(EventDispatcher::new());
    let uploader = uploader_of(storage, dispatcher, UploaderOptions::default()).unwrap();

    let pending = initialize(&uploader, new_upload("test.txt", 4));
    let message = "requires a configured shared lock";
    assert_exception(pending, "ValidationException", message);
}

#[rstest]
fn testLocalStorageEnforcesQuotaAndCompletesThroughVerifiedAssembly() {
    let directory = tempfile::tempdir().unwrap();
    let path = |name| directory.path().join(name).to_str().unwrap().to_owned();
    let storage = LocalStorage::new(path("files"), path("pending"), None, None);
    let storage = Arc::new(storage.unwrap());
    let options = UploaderOptions {
        chunk_size: 4,
        max_pending_per_owner: 1,
        ..UploaderOptions::default()
    };
    let shared = Arc::<LocalStorage>::clone(&storage);
    let uploader = uploader_of(shared, Arc::new(EventDispatcher::new()), options).unwrap();

    let pending = initialize(&uploader, new_upload("test.txt", 4)).unwrap();
    let other = initialize(&uploader, new_upload("other.txt", 4));
    let message = "Maximum number of 1 pending uploads";
    assert_exception(other, "ValidationException", message);

    let upload_id = &*pending.upload_id;
    uploader
        .store_chunk(upload_id, 0, ChunkData::new(b"data"))
        .unwrap();
    let completed = uploader.complete_upload(upload_id).unwrap();

    assert_eq!(completed.get_size(), 4);
    assert!(storage.exists(completed.get_storage_path()).unwrap());
}

#[rstest]
fn testPendingUploadQuotaIsSharedByTheFieldsOfAnOwner() {
    let fixture = Fixture::new(UploaderOptions {
        max_pending_per_owner: 2,
        ..UploaderOptions::default()
    });
    let initialize = |filename, field| {
        let context = UploadContext::new(Some("user-1"), None, field);
        let upload = NewUpload {
            context: Some(&context),
            ..new_upload(filename, 4)
        };
        initialize(&fixture.uploader, upload)
    };

    initialize("a.txt", Some("profile.avatar")).unwrap();
    initialize("b.txt", None).unwrap();

    let pending = initialize("c.txt", Some("profile.cover"));
    let message = "Maximum number of 2 pending uploads";
    assert_exception(pending, "ValidationException", message);
}

#[rstest]
fn testStoreChunkRejectsPayloadLargerThanConfiguredChunkSize() {
    let fixture = Fixture::with_chunk_size(4);
    let pending = fixture.initialize("test.txt", 5);

    let stored = fixture.store_chunk(&pending.upload_id, 0, b"12345");
    let message = "exceeds maximum allowed chunk size";
    assert_exception(stored, "ValidationException", message);
}

#[rstest]
fn testCompleteRejectsUnknownUpload(fixture: Fixture) {
    let completed = fixture.uploader.complete_upload("missing");
    assert_exception(completed, "InvalidArgumentException", "does not exist");
}

#[rstest]
fn testCompleteRejectsInvalidHashAlgorithmMetadata(fixture: Fixture) {
    let metadata = php_array! {
        "filename" => "test.txt",
        "fileSize" => 4,
        "mimeType" => "text/plain",
        "totalChunks" => 1,
        "hash" => hash("sha256", b"data"),
        "hashAlgorithm" => PhpArray::new(),
    };
    fixture.storage.initiate("id", &metadata).unwrap();

    let completed = fixture.uploader.complete_upload("id");
    let message = "Invalid file hash algorithm metadata";
    assert_exception(completed, "ValidationException", message);
}

#[rstest]
fn testCompleteRejectsIncompleteCompletedMetadata(fixture: Fixture) {
    let metadata = php_array! { "completedPath" => "completed/id" };
    fixture.storage.initiate("id", &metadata).unwrap();

    let completed = fixture.uploader.complete_upload("id");
    let message = "Completed upload metadata \"filename\" is missing";
    assert_exception(completed, "ValidationException", message);
}

#[rstest]
fn testUploadIdIsUniqueAndPathSafeHex(fixture: Fixture) {
    let mut seen = HashSet::new();
    for _ in 0..20 {
        let upload_id = fixture.initialize("test.txt", 1000).upload_id;
        assert_eq!(upload_id.len(), 32);
        assert!(
            upload_id
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        );
        assert!(seen.insert(upload_id));
    }
}

#[rstest]
fn testOnlyDeclaredGzipChunksAreInflatedBeforeAssembly() {
    let fixture = Fixture::with_chunk_size(16);
    let lookalike = b"\x1f\x8b\x08\x00not-gzip-123";
    let declared = b"inflated content";
    let both = [&lookalike[..], declared].concat();
    let pending = fixture.initialize("mixed.bin", i64::try_from(both.len()).unwrap());

    fixture
        .store_chunk(&pending.upload_id, 0, lookalike)
        .unwrap();
    fixture
        .uploader
        .store_chunk(&pending.upload_id, 1, compressed(&gzencode(declared)))
        .unwrap();
    let completed = fixture.uploader.complete_upload(&pending.upload_id);

    assert_eq!(fixture.read(completed.unwrap().get_storage_path()), both);
}

#[rstest]
fn testStoreChunkVerifiesOptionalSha256Digest(fixture: Fixture) {
    let store = |upload_id: &str, digested: &[u8]| {
        let digest = hash("sha256", digested);
        let chunk = ChunkData {
            digest: Some(&digest),
            ..ChunkData::new(b"data")
        };
        fixture.uploader.store_chunk(upload_id, 0, chunk)
    };
    let upload = fixture.initialize("test.txt", 4);
    store(&upload.upload_id, b"data").unwrap();
    assert_eq!(fixture.chunks(&upload.upload_id), [0]);

    let other = fixture.initialize("other.txt", 4);
    let stored = store(&other.upload_id, b"tampered");
    let message = "Integrity check failed for chunk 0";
    assert_exception(stored, "ValidationException", message);
}

#[rstest]
fn testStoreChunkAcceptsIdenticalRetransmissionWithoutDuplicating(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 1000).upload_id;

    fixture.store_chunk(&upload_id, 0, b"data").unwrap();
    fixture.store_chunk(&upload_id, 0, b"data").unwrap();

    assert_eq!(fixture.chunks(&upload_id), [0]);
}

#[rstest]
fn testStoreChunkOverwriteAttemptPreservesOriginalData(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 8).upload_id;

    fixture.store_chunk(&upload_id, 0, b"original").unwrap();

    let stored = fixture.store_chunk(&upload_id, 0, b"tampered");
    let message = "already been uploaded";
    assert_exception(stored, "InvalidArgumentException", message);

    // The rejected overwrite must not add a duplicate or replace the stored
    // chunk.
    assert_eq!(fixture.chunks(&upload_id), [0]);
    let completed = fixture.uploader.complete_upload(&upload_id).unwrap();
    assert_eq!(fixture.read(completed.get_storage_path()), b"original");
}

#[rstest]
fn testCompleteUploadCleansUpOnFailure(fixture: Fixture) {
    // Force hash failure by initializing with a hash and then uploading
    // different content.
    let upload = NewUpload {
        hash: Some("invalid-hash"),
        ..new_upload("test.txt", 4)
    };
    let upload_id = initialize(&fixture.uploader, upload).unwrap().upload_id;
    fixture.store_chunk(&upload_id, 0, b"data").unwrap();

    let completed = fixture.uploader.complete_upload(&upload_id);
    assert_exception(completed, "ValidationException", "integrity check failed");

    assert!(fixture.metadata(&upload_id).is_none());
}

#[rstest]
fn testTransientCompletionFailureCanRetryWithoutRetransmittingChunks() {
    let assembled_paths = Arc::new(Mutex::new(Vec::new()));
    let paths = Arc::clone(&assembled_paths);
    let dispatcher = EventDispatcher::new();
    let listener = Listener::closure(move |event, _, _| {
        let event = event.downcast_ref::<UploadAssembledEvent>().unwrap();
        let path = event.get_upload().get_storage_path().to_owned();
        let attempt = {
            let mut paths = paths.lock().unwrap();
            paths.push(path);
            paths.len()
        };
        if attempt == 1 {
            return Err(scanner_unavailable().into());
        }
        Ok(())
    });
    dispatcher
        .add_listener(UPLOAD_ASSEMBLED_EVENT, listener, 0)
        .unwrap();
    let fixture = Fixture::with_dispatcher(dispatcher, UploaderOptions::default());
    let upload_id = fixture.initialize("retry.txt", 4).upload_id;
    fixture.store_chunk(&upload_id, 0, b"data").unwrap();

    assert_scanner_unavailable(fixture.uploader.complete_upload(&upload_id));

    assert!(fixture.metadata(&upload_id).is_some());
    assert_eq!(fixture.chunks(&upload_id), [0]);
    let assembled_path = assembled_paths.lock().unwrap()[0].clone();
    assert!(!fixture.storage.exists(&assembled_path).unwrap());

    let completed = fixture.uploader.complete_upload(&upload_id).unwrap();
    assert_eq!(completed.get_client_original_name(), "retry.txt");
}

#[rstest]
fn testCompleteUpload(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 4).upload_id;
    fixture.store_chunk(&upload_id, 0, b"data").unwrap();

    let result = fixture.uploader.complete_upload(&upload_id).unwrap();

    assert_eq!(result.get_client_original_name(), "test.txt");
    assert!(result.get_storage_path().starts_with(".tmp/completed/"));
    assert_eq!(result.get_mime_type(), "text/plain");
    assert_eq!(result.get_size(), 4);
    assert_eq!(result.get_id(), upload_id);
}

#[rstest]
fn testCompletedTtlStartsWhenAssemblyCompletes(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 4).upload_id;
    let metadata = fixture.metadata(&upload_id).unwrap();
    assert!(!metadata.contains_key(&Key::from("expiresAt")));

    fixture.store_chunk(&upload_id, 0, b"data").unwrap();
    let completed_at = time();
    let completed = fixture.uploader.complete_upload(&upload_id).unwrap();

    let expires_at = completed.get_expires_at().timestamp();
    let ttl = Uploader::DEFAULT_COMPLETED_TTL;
    assert!((completed_at + ttl..=time() + ttl).contains(&expires_at));
}

#[rstest]
#[case::zero(0)]
#[case::negative(-100)]
fn testInitializeUploadRejectsANonPositiveSize(fixture: Fixture, #[case] file_size: i64) {
    let pending = initialize(&fixture.uploader, new_upload("empty.txt", file_size));
    let message = "File size must be greater than zero";
    assert_exception(pending, "InvalidArgumentException", message);
}

#[rstest]
#[case::empty_filename("", "text/plain", None)]
#[case::empty_mime_type("empty.txt", "", None)]
#[case::empty_hash("empty.txt", "text/plain", Some(""))]
fn testInitializeUploadRejectsMetadataThatCannotComplete(
    fixture: Fixture,
    #[case] filename: &str,
    #[case] mime_type: &str,
    #[case] hash: Option<&str>,
) {
    let upload = NewUpload {
        mime_type: mime_type.as_bytes(),
        hash,
        ..new_upload(filename, 4)
    };
    let pending = initialize(&fixture.uploader, upload);
    assert_exception(pending, "InvalidArgumentException", "");
}

#[rstest]
#[case::negative_index(1000, -1, "Chunk index -1 is out of range [0, 1)")]
#[case::index_past_the_only_chunk(1000, 5, "Chunk index 5 is out of range [0, 1)")]
#[case::index_equal_to_the_chunk_count(
    15 * MEGABYTE,
    3,
    "Chunk index 3 is out of range [0, 3)"
)]
fn testStoreChunkRejectsAnOutOfRangeIndex(
    fixture: Fixture,
    #[case] file_size: i64,
    #[case] index: i64,
    #[case] message: &str,
) {
    let upload_id = fixture.initialize("test.txt", file_size).upload_id;
    let stored = fixture.store_chunk(&upload_id, index, b"data");
    assert_exception(stored, "InvalidArgumentException", message);
}

#[rstest]
#[case::only_chunk(
    5,
    0,
    b"123456",
    "Chunk 0 size of 6 bytes exceeds the expected size of 5 bytes."
)]
#[case::last_chunk(
    10,
    1,
    b"123",
    "Chunk 1 size of 3 bytes exceeds the expected size of 2 bytes."
)]
fn testStoreChunkRejectsMoreBytesThanTheDeclaredFileSize(
    #[case] file_size: i64,
    #[case] index: i64,
    #[case] chunk: &[u8],
    #[case] message: &str,
) {
    let fixture = Fixture::with_chunk_size(8);
    let upload_id = fixture.initialize("test.txt", file_size).upload_id;

    let error = fixture.store_chunk(&upload_id, index, chunk).unwrap_err();
    assert_eq!(error.message(), message);
    assert!(matches!(error, Error::Validation { .. }));

    assert_eq!(fixture.chunks(&upload_id), NO_CHUNKS);
}

#[rstest]
fn testStoreChunkRejectsChunksOfACompletedUpload(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 4).upload_id;
    fixture.store_chunk(&upload_id, 0, b"data").unwrap();
    fixture.uploader.complete_upload(&upload_id).unwrap();

    let stored = fixture.store_chunk(&upload_id, 0, b"data");
    let message = format!("Upload \"{upload_id}\" is already completed.");
    assert_exception(stored, "InvalidArgumentException", &message);
    assert_eq!(fixture.chunks(&upload_id), NO_CHUNKS);
}

#[rstest]
fn testGetProgressReportsAllChunksOfACompletedUploadAsStored(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 11 * MEGABYTE).upload_id;
    for (index, (byte, megabytes)) in [(b'a', 5), (b'b', 5), (b'c', 1)].into_iter().enumerate() {
        let chunk = vec![byte; megabytes * 1024 * 1024];
        let index = i64::try_from(index).unwrap();
        fixture.store_chunk(&upload_id, index, &chunk).unwrap();
    }
    fixture.uploader.complete_upload(&upload_id).unwrap();

    let progress = fixture.uploader.get_progress(&upload_id).unwrap();
    assert_eq!(progress.stored_chunks, 3);
    assert_eq!(progress.total_chunks, 3);
    assert_eq!(progress.percent_complete, 100);
    assert_eq!(progress.chunk_indices, [0, 1, 2]);
}

#[rstest]
fn testStoreChunkAcceptsValidIndex(fixture: Fixture) {
    // 15MB file with 5MB chunk size = 3 total chunks
    let result = fixture.initialize("test.txt", 15 * MEGABYTE);
    assert_eq!(result.total_chunks, 3);

    // Index 0 of 3 should be valid
    fixture.store_chunk(&result.upload_id, 0, b"data").unwrap();
    assert_eq!(fixture.chunks(&result.upload_id).len(), 1);

    // Index 2 of 3 should be valid (last chunk)
    fixture.store_chunk(&result.upload_id, 2, b"data").unwrap();
    assert_eq!(fixture.chunks(&result.upload_id).len(), 2);
}

#[rstest]
fn testStoreChunkRejectsDeclaredCompressionWhenDisabled() {
    let fixture = Fixture::new(UploaderOptions::default());
    let upload_id = fixture.initialize("test.txt", 1000).upload_id;

    let chunk = gzencode(b"data");
    let stored = fixture
        .uploader
        .store_chunk(&upload_id, 0, compressed(&chunk));
    let message = "compression is not enabled";
    assert_exception(stored, "ValidationException", message);
}

#[rstest]
fn testStoreChunkThrowsOnCorruptGzipData(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 1000).upload_id;

    // Declared compressed but the payload is not valid gzip
    let corrupt = compressed(b"\x1f\x8b\x00\x00\x00\x00\x00\x00corrupt-not-valid-gzip");
    let stored = fixture.uploader.store_chunk(&upload_id, 0, corrupt);
    let message = "Failed to decompress gzip chunk 0";
    assert_exception(stored, "ValidationException", message);
}

#[rstest]
fn testStoreChunkRejectsDecompressedDataLargerThanChunkSize() {
    let fixture = Fixture::with_chunk_size(8);
    let upload_id = fixture.initialize("test.txt", 9).upload_id;

    let chunk = gzencode(b"123456789");
    let stored = fixture
        .uploader
        .store_chunk(&upload_id, 0, compressed(&chunk));
    let message =
        "Decompressed chunk 0 size of 9 bytes exceeds maximum allowed chunk size of 8 bytes";
    assert_exception(stored, "ValidationException", message);
}

#[rstest]
fn testCompleteUploadRejectsAssembledSizeMismatch(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 5).upload_id;
    fixture.store_chunk(&upload_id, 0, b"data").unwrap();

    let error = fixture.uploader.complete_upload(&upload_id).unwrap_err();
    assert!(matches!(error, Error::Validation { .. }));
    assert_eq!(
        error.message(),
        "Assembled file size 4 bytes does not match declared file size of 5 bytes."
    );

    assert!(fixture.metadata(&upload_id).is_none());
    assert!(!fixture.storage.exists("test/test.txt").unwrap());
}

#[rstest]
fn testGetProgressReturnsCorrectPercentage(fixture: Fixture) {
    // With 5MB chunk size, 15MB file should have 3 chunks
    let result = fixture.initialize("test.txt", 15 * MEGABYTE);
    let upload_id = result.upload_id;
    assert_eq!(result.total_chunks, 3);

    for (index, stored_chunks, percent_complete) in [(0, 1, 33), (1, 2, 67), (2, 3, 100)] {
        fixture.store_chunk(&upload_id, index, b"data").unwrap();

        let progress = fixture.uploader.get_progress(&upload_id).unwrap();
        assert_eq!(progress.upload_id, upload_id);
        assert_eq!(progress.stored_chunks, stored_chunks);
        assert_eq!(progress.total_chunks, 3);
        assert_eq!(progress.percent_complete, percent_complete);
        assert_eq!(progress.chunk_indices, (0..=index).collect::<Vec<_>>());
    }
}

#[rstest]
fn testCancelUploadCleansUp(fixture: Fixture) {
    let upload_id = fixture.initialize("test.txt", 1000).upload_id;
    fixture.store_chunk(&upload_id, 0, b"data").unwrap();
    assert_eq!(fixture.chunks(&upload_id).len(), 1);

    fixture.uploader.cancel_upload(&upload_id).unwrap();

    assert!(fixture.metadata(&upload_id).is_none());
    assert_eq!(fixture.chunks(&upload_id), NO_CHUNKS);
}

#[rstest]
fn testCompletionIsIdempotentAndCancelDoesNotDeleteUploadedFile(fixture: Fixture) {
    let upload_id = fixture.initialize("stable.txt", 4).upload_id;
    fixture.store_chunk(&upload_id, 0, b"data").unwrap();

    let first = fixture.uploader.complete_upload(&upload_id).unwrap();
    let second = fixture.uploader.complete_upload(&upload_id).unwrap();
    fixture.uploader.cancel_upload(&upload_id).unwrap();

    assert!(fixture.storage.exists(first.get_storage_path()).unwrap());
    assert!(loose_equals(&first.value(), &second.value()));
}

#[rstest]
fn testGetProgressOnUnknownUploadReturnsZeroProgress(fixture: Fixture) {
    let progress = fixture.uploader.get_progress("unknown").unwrap();
    assert_eq!(progress.total_chunks, 0);
    assert_eq!(progress.percent_complete, 0);
}

#[rstest]
fn testGetConfigReturnsTheConfiguredLimits() {
    let allowed_types = vec!["image/png".to_owned(), "image/webp".to_owned()];
    let fixture = Fixture::new(UploaderOptions {
        chunk_size: MEGABYTE,
        compression_enabled: true,
        max_size: 10_000_000,
        allowed_types: allowed_types.clone(),
        integrity_algorithm: "sha512".to_owned(),
        ..UploaderOptions::default()
    });

    let expected = UploaderConfig {
        max_size: 10_000_000,
        allowed_types,
        chunk_size: MEGABYTE,
        integrity_algorithm: "sha512".to_owned(),
        compression: true,
    };
    assert_eq!(*fixture.uploader.get_config(), expected);
}

#[rstest]
fn testGetNameReturnsTheConfiguredName() {
    let fixture = Fixture::new(UploaderOptions {
        name: "avatar".to_owned(),
        ..UploaderOptions::default()
    });
    assert_eq!(fixture.uploader.get_name(), "avatar");
}

#[rstest]
fn testInitializeUploadWithMaxSizeConstraint() {
    let fixture = Fixture::new(UploaderOptions {
        max_size: 1000,
        ..UploaderOptions::default()
    });
    let upload = NewUpload {
        mime_type: b"application/octet-stream",
        ..new_upload("big.bin", 2000)
    };
    let pending = initialize(&fixture.uploader, upload);
    let message = "exceeds maximum allowed size";
    assert_exception(pending, "ValidationException", message);
}

#[rstest]
fn testCompleteUploadWithValidHash(fixture: Fixture) {
    let content = b"test content for hashing";
    let hash = hash("sha256", content);
    let upload = NewUpload {
        hash: Some(&hash),
        ..new_upload("test.txt", i64::try_from(content.len()).unwrap())
    };
    let upload_id = initialize(&fixture.uploader, upload).unwrap().upload_id;
    fixture.store_chunk(&upload_id, 0, content).unwrap();

    let result = fixture.uploader.complete_upload(&upload_id).unwrap();

    assert_eq!(result.get_client_original_name(), "test.txt");
}

#[rstest]
fn testManyShuffledChunksReassembleBytePerfect() {
    // A realistic chunk count, stored out of order (delivery is not
    // guaranteed in-order), then assembled and compared byte-for-byte, not
    // just by length.
    // Compression stays enabled on purpose: random bytes that happen to
    // start with the gzip magic (\x1f\x8b) must never be inflated, because
    // chunks are only decoded when the transport explicitly declares them
    // compressed.
    let fixture = Fixture::with_chunk_size(256);
    // 44 full chunks + 1 partial = 45 chunks
    let file_size = 44 * 256 + 137;
    let original = random_bytes(file_size).unwrap();

    let result = fixture.initialize("large.bin", file_size);
    assert_eq!(result.total_chunks, 45);

    // 7 and 45 have no common factor, so this gives each chunk once.
    let chunks: Vec<_> = original.chunks(256).collect();
    for index in (0..chunks.len()).map(|step| (step * 7 + 3) % chunks.len()) {
        let position = i64::try_from(index).unwrap();
        fixture
            .store_chunk(&result.upload_id, position, chunks[index])
            .unwrap();
    }

    let completed = fixture.uploader.complete_upload(&result.upload_id);
    let assembled = fixture.read(completed.unwrap().get_storage_path());
    assert_eq!(assembled.len(), original.len());
    assert_eq!(hash("sha256", &original), hash("sha256", &assembled));
}
