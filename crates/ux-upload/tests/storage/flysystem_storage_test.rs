//! Port of `FlysystemStorageTest`. The tests that replace a native PHP
//! function have no counterpart.
//!
//! Upstream: symfony/ux-upload tests/Storage/FlysystemStorageTest.php

use std::fs;
use std::sync::Arc;

use php_value::clock::time;
use php_value::php_array;
use php_value::stream::temp_stream;
use rstest::rstest;
use symfony_lock::LockInterface as _;
use symfony_lock::lock_factory::LockFactory;
use symfony_lock::store::InMemoryStore;
use symfony_ux_upload::exception::Result;
use symfony_ux_upload::storage::flysystem::{
    FilesystemError, FilesystemException, StorageAttributes,
};
use symfony_ux_upload::storage::{
    ChunkWriteResult, FlysystemStorage, PrunableStorageInterface as _, StorageInterface as _,
};

use crate::helpers::filesystem::{Returned, StubFilesystem};
use crate::helpers::{NO_CALLS, assert_exception, hash};

const METADATA: &str = ".tmp/abc123/metadata.json";
const CHUNK: &str = ".tmp/abc123/chunk_0";
const COMPLETED: &str = ".tmp/completed/2000000000-abc123.txt";

fn storage(filesystem: StubFilesystem) -> FlysystemStorage {
    FlysystemStorage::new(Arc::new(filesystem), None, None, None).unwrap()
}

/// `$storage->storeChunk('abc123', 0, $data, hash('sha256', $data))`.
fn store_chunk(storage: &FlysystemStorage, data: &str) -> Result<ChunkWriteResult> {
    let digest = hash("sha256", data.as_bytes());
    storage.store_chunk("abc123", 0, data.as_bytes(), &digest)
}

/// A session with, or without, its first chunk.
fn session(has_chunk: bool) -> StubFilesystem {
    StubFilesystem {
        files: [(METADATA, true), (CHUNK, has_chunk)].into(),
        read: Some(Ok(b"{}".to_vec())),
        ..StubFilesystem::default()
    }
}

/// A session of one chunk that is ready for its assembly.
fn assembly() -> StubFilesystem {
    StubFilesystem {
        files: [(METADATA, true), (COMPLETED, false)].into(),
        read: Some(Ok(br#"{"filename":"test.txt","totalChunks":1}"#.to_vec())),
        ..StubFilesystem::default()
    }
}

#[rstest]
fn testAtomicChunkRetryAcceptsTheSameContent() {
    let filesystem = Arc::new(StubFilesystem {
        read_stream: Some(Ok("same-content")),
        ..session(true)
    });
    let operator = Arc::<StubFilesystem>::clone(&filesystem);
    let storage = FlysystemStorage::new(operator, None, None, None).unwrap();

    let written = store_chunk(&storage, "same-content").unwrap();

    assert_eq!(written, ChunkWriteResult::AlreadyPresent);
    assert_eq!(filesystem.calls(), NO_CALLS);
}

#[rstest]
fn testAtomicChunkRetryRejectsDifferentContent() {
    let storage = storage(StubFilesystem {
        read_stream: Some(Ok("original")),
        ..session(true)
    });

    let error = store_chunk(&storage, "replacement").unwrap_err();
    let class = "Symfony\\UX\\Upload\\Exception\\InvalidArgumentException";
    assert_eq!(error.class(), Some(class));
    assert!(error.message().contains("different content"), "{error}");
}

#[rstest]
fn testAtomicChunkWriteStoresNewContent() {
    let filesystem = Arc::new(session(false));
    let operator = Arc::<StubFilesystem>::clone(&filesystem);
    let storage = FlysystemStorage::new(operator, None, None, None).unwrap();

    let written = store_chunk(&storage, "data").unwrap();

    assert_eq!(written, ChunkWriteResult::Stored);
    assert_eq!(filesystem.calls(), [format!("write({CHUNK}, data)")]);
}

#[rstest]
fn testAssemblyRejectsAnUnusableTemporaryDirectory() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ux-upload-test");
    fs::write(&path, "").unwrap();
    let storage = FlysystemStorage::new(Arc::new(assembly()), path.to_str(), None, None).unwrap();

    let assembled = storage.assemble("abc123", None, Some(2_000_000_000));
    assert_exception(
        assembled,
        "StorageException",
        "Cannot create Flysystem assembly directory",
    );
}

#[rstest]
fn testAssemblyPreservesFailureWhenCleanupAlsoFails() {
    let mut filesystem = assembly();
    filesystem.files.insert(CHUNK, false);
    let error = FilesystemError::new("UnableToDeleteFile", "cleanup failed");
    filesystem.delete = Some(Err(error));
    let storage = storage(filesystem);

    let assembled = storage.assemble("abc123", None, Some(2_000_000_000));
    assert_exception(assembled, "StorageException", "Missing chunk: 0");
}

#[rstest]
fn testPruneSkipsSessionWhenItsLifecycleLockIsBusy() {
    let created_at = time() - 7200;
    let filesystem = Arc::new(StubFilesystem {
        directory: Some((
            ".tmp",
            vec![StorageAttributes::Directory(".tmp/busy".to_owned())],
        )),
        files: [(".tmp/busy/metadata.json", true)].into(),
        read: Some(Ok(format!(r#"{{"createdAt":{created_at}}}"#).into_bytes())),
        ..StubFilesystem::default()
    });
    let store = Arc::new(InMemoryStore::default());
    let lock = LockFactory::new(Arc::<InMemoryStore>::clone(&store)).create_lock(
        "ux_upload_lifecycle_busy",
        None,
        true,
    );
    assert!(lock.acquire(false).unwrap());

    let operator = Arc::<StubFilesystem>::clone(&filesystem);
    let factory = LockFactory::new(store);
    let storage = FlysystemStorage::new(operator, None, None, Some(factory)).unwrap();
    storage.prune(3600).unwrap();

    assert_eq!(filesystem.calls(), NO_CALLS);
}

type Operation = fn(&FlysystemStorage) -> Result<()>;

#[expect(clippy::unnecessary_wraps, reason = "what a stub returns")]
/// `UnableToWriteFile::atLocation($location)` and the like.
fn unable<T>(class: &str) -> Returned<T> {
    Some(Err(FilesystemError::new(class, "Unable to do it.")))
}

#[rstest]
#[case::read(
    StubFilesystem { read_stream: unable("UnableToReadFile"), ..Default::default() },
    |storage: &FlysystemStorage| storage.read("file.txt").map(drop),
)]
#[case::write_a_string(
    StubFilesystem { write: unable("UnableToWriteFile"), ..Default::default() },
    |storage: &FlysystemStorage| storage.write("file.txt", "data".into()),
)]
#[case::write_a_stream(
    StubFilesystem { write_stream: unable("UnableToWriteFile"), ..Default::default() },
    |storage: &FlysystemStorage| storage.write("file.txt", temp_stream(b"").into()),
)]
#[case::delete(
    StubFilesystem {
        files: [("file.txt", true)].into(),
        delete: unable("UnableToDeleteFile"),
        ..Default::default()
    },
    |storage: &FlysystemStorage| storage.delete("file.txt"),
)]
#[case::check_existence_before_delete(
    StubFilesystem::default(),
    |storage: &FlysystemStorage| storage.delete("file.txt"),
)]
#[case::initiate(
    StubFilesystem { write: unable("UnableToWriteFile"), ..Default::default() },
    |storage: &FlysystemStorage| storage.initiate("abc123", &php_array! { "filename" => "file.txt" }),
)]
#[case::read_session_metadata(
    StubFilesystem { read: unable("UnableToReadFile"), ..session(true) },
    |storage: &FlysystemStorage| store_chunk(storage, "data").map(drop),
)]
#[case::store_a_chunk(
    StubFilesystem { write: unable("UnableToWriteFile"), ..session(false) },
    |storage: &FlysystemStorage| store_chunk(storage, "data").map(drop),
)]
#[case::publish_an_assembled_file(
    StubFilesystem {
        files: [(METADATA, true), (COMPLETED, false), (CHUNK, true)].into(),
        read_stream: Some(Ok("data")),
        write_stream: unable("UnableToWriteFile"),
        ..assembly()
    },
    |storage: &FlysystemStorage| storage.assemble("abc123", None, Some(2_000_000_000)).map(drop),
)]
fn testFilesystemFailuresSurfaceAsStorageExceptions(
    #[case] filesystem: StubFilesystem,
    #[case] operation: Operation,
) {
    let error = operation(&storage(filesystem)).unwrap_err();

    let class = "Symfony\\UX\\Upload\\Exception\\StorageException";
    assert_eq!(error.class(), Some(class));
    let previous = error.previous().expect("the exception of Flysystem");
    assert!(previous.downcast_ref::<FilesystemException>().is_some());
}
