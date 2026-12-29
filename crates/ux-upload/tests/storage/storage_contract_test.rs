//! Port of `StorageContractTest`. Flysystem runs on a real local adapter.
//!
//! Upstream: symfony/ux-upload tests/Storage/StorageContractTest.php

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use php_value::clock::time;
use php_value::datetime::{DateTimeImmutable, TimeZone};
use php_value::stream::temp_stream;
use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_ux_upload::exception::Result;
use symfony_ux_upload::security::UploadContext;
use symfony_ux_upload::storage::{
    ChunkWriteResult, FlysystemStorage, InMemoryStorage, LocalStorage, PrunableStorageInterface,
    StorageInterface,
};
use symfony_ux_upload::test::UploadedFileFactory;
use symfony_ux_upload::upload::{UploadedFile, UploadedFileAccess, UploadedFileArguments};
use tempfile::TempDir;

use crate::helpers::filesystem::LocalFilesystem;
use crate::helpers::{assert_exception, assert_same, bytes, contents, hash};

const ID: &str = "0123456789abcdef0123456789abcdef";
const OTHER_ID: &str = "fedcba9876543210fedcba9876543210";

/// `storageNames()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    Memory,
    Local,
    Flysystem,
}

/// `StorageInterface&PrunableStorageInterface`.
trait PrunableStorage: StorageInterface + PrunableStorageInterface {}

impl<S: StorageInterface + PrunableStorageInterface> PrunableStorage for S {}

/// `createStorage($name)`, with the directory that goes with the test.
struct Storage {
    inner: Arc<dyn PrunableStorage>,
    session_root: PathBuf,
    _directory: TempDir,
}

impl Name {
    fn storage(self) -> Storage {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let session_root = match self {
            Self::Memory => PathBuf::new(),
            Self::Local => root.join("storage/.tmp"),
            Self::Flysystem => root.join("flysystem/.tmp"),
        };
        let path = |name| root.join(name).to_str().unwrap().to_owned();
        let storage: Arc<dyn PrunableStorage> = match self {
            Self::Memory => Arc::new(InMemoryStorage::new(None).unwrap()),
            Self::Local => {
                let temp_dir = session_root.to_str().unwrap();
                Arc::new(LocalStorage::new(path("storage"), temp_dir, None, None).unwrap())
            }
            Self::Flysystem => {
                let filesystem = Arc::new(LocalFilesystem(root.join("flysystem")));
                let assembly = path("assembly");
                Arc::new(FlysystemStorage::new(filesystem, Some(&assembly), None, None).unwrap())
            }
        };
        Storage {
            inner: storage,
            session_root,
            _directory: directory,
        }
    }
}

impl Storage {
    /// `$storage` as the interface.
    fn shared(&self) -> Arc<dyn StorageInterface> {
        Arc::<dyn PrunableStorage>::clone(&self.inner)
    }

    /// `$storage->initiate($id, $metadata)`.
    fn initiate(&self, id: &str, metadata: &PhpArray) {
        self.inner.initiate(id, metadata).unwrap();
    }

    /// `$storage->storeChunk($id, $index, $data, hash('sha256', $data))`.
    fn store_chunk(&self, id: &str, index: i64, data: &str) -> Result<ChunkWriteResult> {
        let digest = hash("sha256", data.as_bytes());
        self.inner.store_chunk(id, index, data.as_bytes(), &digest)
    }

    fn write(&self, path: &str, content: &str) {
        self.inner.write(path, content.into()).unwrap();
    }

    fn exists(&self, path: &str) -> bool {
        self.inner.exists(path).unwrap()
    }

    fn metadata(&self, id: &str) -> Option<PhpArray> {
        self.inner.get_metadata(id).unwrap()
    }

    fn chunks(&self, id: &str) -> Vec<i64> {
        self.inner.list_chunks(id).unwrap()
    }

    /// `$storage->countPendingByContext($context)`.
    fn pending(&self, owner: Option<&str>, tenant: Option<&str>, field: Option<&str>) -> i64 {
        let context = UploadContext::new(owner, tenant, field);
        self.inner.count_pending_by_context(&context).unwrap()
    }

    fn write_session_file(&self, relative_path: &str, content: &str) {
        let path = self.session_root.join(relative_path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn contents(&self, path: &str) -> Vec<u8> {
        bytes(self.inner.read(path).unwrap())
    }
}

#[rstest]
fn testWritesReadsAndDeletesFiles(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();

    storage.write("documents/string.txt", "Hello World");
    let stream = temp_stream(b"stream content");
    storage
        .inner
        .write("documents/stream.txt", stream.into())
        .unwrap();

    assert!(storage.exists("documents/string.txt"));
    assert_eq!(storage.contents("documents/string.txt"), b"Hello World");
    assert_eq!(storage.contents("documents/stream.txt"), b"stream content");
    assert!(!storage.exists("documents/unknown.txt"));

    storage.inner.delete("documents/string.txt").unwrap();
    storage.inner.delete("documents/string.txt").unwrap();

    assert!(!storage.exists("documents/string.txt"));
    assert!(storage.exists("documents/stream.txt"));
}

#[rstest]
fn testReadingAMissingFileFails(#[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name) {
    assert_exception(
        name.storage().inner.read("missing.txt"),
        "StorageException",
        "not found",
    );
}

#[rstest]
fn testKeepsSessionMetadata(#[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name) {
    let storage = name.storage();
    let metadata = php_array! {
        "filename" => "doc.pdf",
        "fileSize" => 5000,
        "totalChunks" => 3,
        "mimeType" => "application/pdf",
    };

    assert!(storage.metadata(ID).is_none());

    storage.initiate(ID, &metadata);

    assert_same(metadata, storage.metadata(ID).unwrap());
}

#[rstest]
fn testStoringAChunkRequiresASession(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    assert_exception(
        name.storage().store_chunk(ID, 0, "data"),
        "UploadSessionNotFoundException",
        "",
    );
}

#[rstest]
fn testAnIdenticalChunkRetryIsIdempotent(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    storage.initiate(
        ID,
        &php_array! { "filename" => "f.txt", "totalChunks" => 1 },
    );

    let first = storage.store_chunk(ID, 0, "first").unwrap();
    assert_eq!(first, ChunkWriteResult::Stored);
    let retry = storage.store_chunk(ID, 0, "first").unwrap();
    assert_eq!(retry, ChunkWriteResult::AlreadyPresent);
    assert_eq!(storage.chunks(ID), [0]);
}

#[rstest]
fn testADivergentChunkIsRejectedAndTheOriginalKept(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    storage.initiate(
        ID,
        &php_array! { "filename" => "f.txt", "totalChunks" => 1 },
    );
    storage.store_chunk(ID, 0, "first").unwrap();

    let error = storage.store_chunk(ID, 0, "other").unwrap_err();
    let class = "Symfony\\UX\\Upload\\Exception\\InvalidArgumentException";
    assert_eq!(error.class(), Some(class));
    assert!(error.message().contains("different content"), "{error}");

    let assembled = storage.inner.assemble(ID, None, None).unwrap();
    assert_eq!(storage.contents(&assembled.path), b"first");
}

#[rstest]
fn testListsStoredChunksInOrder(#[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name) {
    let storage = name.storage();
    storage.initiate(
        ID,
        &php_array! { "filename" => "f.txt", "totalChunks" => 12 },
    );

    // Indexes past 9 expose a lexicographic directory listing.
    for index in [11, 3, 0, 10, 2, 9, 1, 8, 4, 7, 5, 6] {
        storage.store_chunk(ID, index, &index.to_string()).unwrap();
    }

    assert_eq!(storage.chunks(ID), (0..=11).collect::<Vec<_>>());
    assert_eq!(storage.chunks(OTHER_ID), [0; 0]);
}

#[rstest]
fn testAssemblesChunksInOrderAndMeasuresThem(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let metadata = php_array! {
        "filename" => "greeting.txt",
        "fileSize" => 11,
        "totalChunks" => 2,
    };
    storage.initiate(ID, &metadata);
    storage.store_chunk(ID, 1, "World").unwrap();
    storage.store_chunk(ID, 0, "Hello ").unwrap();

    let assembled = storage.inner.assemble(ID, Some("sha256"), None).unwrap();

    assert!(storage.exists(&assembled.path));
    assert_eq!(storage.contents(&assembled.path), b"Hello World");
    assert_eq!(assembled.size, 11);
    assert_eq!(assembled.hash, Some(hash("sha256", b"Hello World")));
    let assembled = storage.inner.assemble(ID, None, None).unwrap();
    assert_eq!(assembled.hash, None);
}

#[rstest]
fn testAssemblyRejectsAMissingChunk(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    storage.initiate(
        ID,
        &php_array! { "filename" => "f.txt", "totalChunks" => 3 },
    );
    storage.store_chunk(ID, 0, "A").unwrap();
    storage.store_chunk(ID, 2, "C").unwrap();

    let assembled = storage.inner.assemble(ID, None, None);
    assert_exception(assembled, "StorageException", "Missing chunk: 1");
}

#[rstest]
fn testAssemblyRequiresASession(#[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name) {
    assert_exception(
        name.storage().inner.assemble(ID, None, None),
        "UploadSessionNotFoundException",
        "",
    );
}

#[rstest]
fn testCompletedPathKeepsANormalizedExtension(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let expires_at = time() + 3600;

    for (filename, suffix) in [("report.PDF", ".pdf"), ("LICENSE", "")] {
        let id = hash("md5", filename.as_bytes());
        storage.initiate(
            &id,
            &php_array! { "filename" => filename, "totalChunks" => 1 },
        );
        storage.store_chunk(&id, 0, "data").unwrap();

        let assembled = storage.inner.assemble(&id, None, Some(expires_at));
        let expected = format!(".tmp/completed/{expires_at}-{id}{suffix}");
        assert_eq!(assembled.unwrap().path, expected);
    }
}

#[rstest]
fn testAssemblyReplacesAnUncommittedObjectAtTheCompletedPath(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let expires_at = time() + 3600;
    let metadata = php_array! { "filename" => "file.txt", "fileSize" => 4, "totalChunks" => 1 };
    storage.initiate(ID, &metadata);
    storage.store_chunk(ID, 0, "good").unwrap();
    let path = format!(".tmp/completed/{expires_at}-{ID}.txt");
    storage.write(&path, "partial leftover");

    let assembled = storage
        .inner
        .assemble(ID, Some("sha256"), Some(expires_at))
        .unwrap();

    assert_eq!(storage.contents(&assembled.path), b"good");
    assert_eq!(assembled.size, 4);
}

#[rstest]
fn testCompletingASessionKeepsItsMetadataAndDropsItsChunks(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let metadata = php_array! {
        "filename" => "file.txt",
        "totalChunks" => 1,
        "ownerId" => "user-1",
    };
    storage.initiate(ID, &metadata);
    storage.store_chunk(ID, 0, "data").unwrap();
    let metadata = php_array! {
        "filename" => "file.txt",
        "ownerId" => "user-1",
        "completedPath" => ".tmp/completed/file.txt",
    };

    storage.inner.complete_session(ID, &metadata).unwrap();

    assert_same(metadata, storage.metadata(ID).unwrap());
    assert_eq!(storage.chunks(ID), [0; 0]);
    assert_eq!(storage.pending(Some("user-1"), None, None), 0);
}

#[rstest]
fn testAbortRemovesTheWholeSession(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let metadata = |filename: &str, total_chunks: i64| {
        php_array! {
            "filename" => filename,
            "totalChunks" => total_chunks,
            "ownerId" => "user-1",
        }
    };
    storage.initiate(ID, &metadata("file.txt", 2));
    storage.initiate(OTHER_ID, &metadata("other.txt", 1));
    storage.store_chunk(ID, 0, "A").unwrap();

    storage.inner.abort(ID).unwrap();
    storage.inner.abort(ID).unwrap();

    assert!(storage.metadata(ID).is_none());
    assert_eq!(storage.chunks(ID), [0; 0]);
    assert_eq!(storage.pending(Some("user-1"), None, None), 1);
    assert!(storage.metadata(OTHER_ID).is_some());
}

#[rstest]
fn testCountsPendingSessionsByContext(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    for (id, metadata) in [
        (
            "mine-1",
            php_array! { "filename" => "a.txt", "ownerId" => "user-1" },
        ),
        (
            "mine-2",
            php_array! { "filename" => "b.txt", "ownerId" => "user-1" },
        ),
        (
            "other-owner",
            php_array! { "filename" => "c.txt", "ownerId" => "user-2" },
        ),
        (
            "other-tenant",
            php_array! { "filename" => "d.txt", "ownerId" => "user-1", "tenantId" => "acme" },
        ),
        (
            "other-field",
            php_array! { "filename" => "f.txt", "ownerId" => "user-1", "field" => "profile.avatar" },
        ),
        (
            "done",
            php_array! { "filename" => "e.txt", "ownerId" => "user-1" },
        ),
    ] {
        storage.initiate(id, &metadata);
    }
    let metadata = php_array! {
        "filename" => "e.txt",
        "ownerId" => "user-1",
        "completedPath" => ".tmp/completed/e.txt",
    };
    storage.inner.complete_session("done", &metadata).unwrap();

    assert_eq!(storage.pending(Some("user-1"), None, None), 3);
    assert_eq!(
        storage.pending(Some("user-1"), None, Some("profile.cover")),
        3
    );
    assert_eq!(storage.pending(Some("user-1"), Some("acme"), None), 1);
    assert_eq!(storage.pending(Some("user-2"), None, None), 1);
    assert_eq!(storage.pending(Some("nobody"), None, None), 0);
}

#[rstest]
fn testPruneRemovesStaleSessionsAndKeepsFreshOnes(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    // The lock of a session is one for the computer, so the names differ.
    let id = |id: &str| format!("{id}-{name:?}").to_lowercase();
    let (stale, undated, fresh) = (id("stale"), id("undated"), id("fresh"));
    let metadata = |filename: &str, age: i64| {
        php_array! {
            "filename" => filename,
            "totalChunks" => 1,
            "createdAt" => time() - age,
        }
    };
    storage.initiate(&stale, &metadata("old.txt", 7200));
    storage.store_chunk(&stale, 0, "old").unwrap();
    let no_date = php_array! { "filename" => "undated.txt", "totalChunks" => 1 };
    storage.initiate(&undated, &no_date);
    storage.initiate(&fresh, &metadata("new.txt", 300));
    storage.store_chunk(&fresh, 0, "new").unwrap();

    storage.inner.prune(3600).unwrap();

    assert!(storage.metadata(&stale).is_none());
    assert_eq!(storage.chunks(&stale), [0; 0]);
    assert!(storage.metadata(&undated).is_none());
    assert!(storage.metadata(&fresh).is_some());
    assert_eq!(storage.chunks(&fresh), [0]);
    assert_eq!(storage.pending(None, None, None), 1);
}

#[rstest]
fn testPruneRemovesAnExpiredCompletedSessionAndItsObject(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let expired = format!("expired-{name:?}").to_lowercase();
    let path = format!(".tmp/completed/{}-{ID}.txt", time() + 3600);
    storage.write(&path, "data");
    let metadata = php_array! { "filename" => "file.txt", "createdAt" => time() - 60 };
    storage.initiate(&expired, &metadata);
    let metadata = php_array! {
        "filename" => "file.txt",
        "completedPath" => path.as_str(),
        "expiresAt" => time() - 1,
    };
    storage.inner.complete_session(&expired, &metadata).unwrap();

    storage.inner.prune(3600).unwrap();

    assert!(!storage.exists(&path));
    assert!(storage.metadata(&expired).is_none());
}

#[rstest]
fn testPruneDeletesOnlyExpiredGeneratedCompletedFiles(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let expired = format!(".tmp/completed/{}-{ID}.txt", time() - 1);
    let fresh = format!(".tmp/completed/{}-{OTHER_ID}.txt", time() + 3600);
    let application_file = "documents/keep.txt";
    let unrecognized = ".tmp/completed/not-a-generated-key.txt";
    for path in [&expired, &fresh, application_file, unrecognized] {
        storage.write(path, "data");
    }

    storage.inner.prune(3600).unwrap();

    assert!(!storage.exists(&expired));
    assert!(storage.exists(&fresh));
    assert!(storage.exists(application_file));
    assert!(storage.exists(unrecognized));
}

#[rstest]
fn testPruningAnEmptyStorageIsANoOp(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    storage.inner.prune(3600).unwrap();
    assert_eq!(storage.pending(None, None, None), 0);
}

#[rstest]
fn testReportsWhetherItIsSharedBetweenHosts(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let is_distributed = name.storage().inner.is_distributed();
    assert_eq!(is_distributed, name == Name::Flysystem);
}

#[rstest]
fn testRejectsAnUploadIdThatIsNotASinglePathSegment(
    #[values(Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage().inner;
    let metadata = php_array! { "filename" => "test.txt", "totalChunks" => 1 };

    for upload_id in ["", ".", "..", "upload.123", "foo/bar", "../etc/passwd"] {
        let initiated = storage.initiate(upload_id, &metadata);
        assert_exception(initiated, "StorageException", "Invalid upload ID");
    }

    assert_exception(
        storage.list_chunks(".."),
        "StorageException",
        "Invalid upload ID",
    );
}

#[rstest]
fn testPruneRemovesSessionsWithMissingOrUnreadableMetadata(
    #[values(Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let (orphan, corrupt) = match name {
        Name::Local => ("orphan-local", "corrupt-local"),
        _ => ("orphan-flysystem", "corrupt-flysystem"),
    };
    storage.write_session_file(&format!("{orphan}/chunk_0"), "data");
    storage.write_session_file(&format!("{corrupt}/metadata.json"), "{invalid json");
    storage.write_session_file("stray-file", "not a session");

    storage.inner.prune(3600).unwrap();

    assert!(!storage.session_root.join(orphan).exists());
    assert!(!storage.session_root.join(corrupt).exists());
    assert!(storage.session_root.join("stray-file").exists());
}

#[rstest]
fn testRejectsMetadataThatIsNotAMap(#[values(Name::Local, Name::Flysystem)] name: Name) {
    let storage = name.storage();

    for (id, json) in [("invalid-0", "true"), ("invalid-1", r#"["value"]"#)] {
        storage.write_session_file(&format!("{id}/metadata.json"), json);

        let metadata = storage.inner.get_metadata(id);
        assert_exception(metadata, "StorageException", "Invalid upload metadata");
    }
}

#[rstest]
fn testPruneDropsPendingMarkersLeftWithoutASession(
    #[values(Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let context = UploadContext::new(Some("ghost"), None, None);
    let marker = format!(".pending/{}/vanished", context.fingerprint());
    storage.write_session_file(&marker, "");
    let corrupt = format!("corrupt-count-{name:?}/metadata.json").to_lowercase();
    storage.write_session_file(&corrupt, "{invalid");

    assert_eq!(storage.pending(Some("ghost"), None, None), 1);
    assert_eq!(storage.pending(None, None, None), 0);

    storage.inner.prune(3600).unwrap();

    assert_eq!(storage.pending(Some("ghost"), None, None), 0);
    assert!(!storage.session_root.join(marker).exists());
}

#[rstest]
fn testUploadedFileReadsIdenticalBytes(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let content = "0123456789abcdef".repeat(131_072).into_bytes();
    let factory = UploadedFileFactory {
        size: i64::try_from(content.len()).unwrap(),
        ..UploadedFileFactory::default()
    };
    let upload = factory.create(Some(storage.shared()), &content).unwrap();

    let stream = upload.open_stream().unwrap();

    assert_eq!(hash("sha256", &contents(&stream)), hash("sha256", &content));
}

#[rstest]
fn testUploadedFileDeletionIsIdempotent(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let factory = UploadedFileFactory::default();
    let content = UploadedFileFactory::DEFAULT_CONTENT;
    let upload = factory.create(Some(storage.shared()), content).unwrap();

    upload.delete().unwrap();
    upload.delete().unwrap();

    assert!(!storage.exists(upload.get_storage_path()));
}

#[rstest]
fn testCleanupWinningTheDeleteRaceRemainsSafe(
    #[values(Name::Memory, Name::Local, Name::Flysystem)] name: Name,
) {
    let storage = name.storage();
    let expires_at = time() - 3600;
    let path = format!(".tmp/completed/{expires_at}-{ID}.txt");
    storage.write(&path, "data");
    let date = |timestamp| DateTimeImmutable::from_timestamp(timestamp, 0, TimeZone::Utc);
    let upload = UploadedFile::new(UploadedFileArguments {
        id: ID.to_owned(),
        uploader: "default".to_owned(),
        path: path.clone(),
        original_name: "document.txt".into(),
        mime_type: "text/plain".into(),
        size: 4,
        created_at: date(expires_at - 3600),
        expires_at: date(expires_at),
        checksum: None,
        checksum_algorithm: None,
        owner_id: None,
        tenant_id: None,
        field_name: None,
        access: Some(UploadedFileAccess::new(storage.shared())),
    })
    .unwrap();

    storage.inner.prune(0).unwrap();
    upload.delete().unwrap();

    assert!(!storage.exists(&path));
}
