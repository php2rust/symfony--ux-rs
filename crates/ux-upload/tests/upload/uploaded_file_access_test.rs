//! Port of `UploadedFileAccessTest`.
//!
//! Upstream: symfony/ux-upload tests/Upload/UploadedFileAccessTest.php

use std::sync::Arc;

use php_value::php_array;
use php_value::stream::{Resource, temp_stream};
use rstest::rstest;
use symfony_ux_upload::storage::{Content, InMemoryStorage, StorageInterface as _};
use symfony_ux_upload::upload::UploadedFileAccess;

use crate::helpers::{StubStorage, contents};

#[rstest]
fn testOpenStreamWrapsStringContentInAReadableStream() {
    let storage = Arc::new(InMemoryStorage::new(None).unwrap());
    storage
        .write(".tmp/completed/file.bin", "binary\0content".into())
        .unwrap();

    let stream = UploadedFileAccess::new(storage).open_stream(".tmp/completed/file.bin");

    assert_eq!(contents(&stream.unwrap()), b"binary\0content");
}

#[rstest]
fn testDeleteRemovesTheObjectAndAbortsTheSession() {
    let storage = Arc::new(InMemoryStorage::new(None).unwrap());
    storage
        .initiate("upload-1", &php_array! { "filename" => "file.txt" })
        .unwrap();
    for file in ["file", "other"] {
        let path = format!(".tmp/completed/{file}.txt");
        storage.write(&path, "data".into()).unwrap();
    }

    UploadedFileAccess::new(Arc::<InMemoryStorage>::clone(&storage))
        .delete("upload-1", ".tmp/completed/file.txt")
        .unwrap();

    assert!(!storage.exists(".tmp/completed/file.txt").unwrap());
    assert!(storage.get_metadata("upload-1").unwrap().is_none());
    assert!(storage.exists(".tmp/completed/other.txt").unwrap());
}

#[rstest]
fn testOpenStreamReturnsStorageStream() {
    let stream = temp_stream(b"");
    let content: Resource = stream.clone();
    let storage = StubStorage::with_read(move |_| Ok(Content::Stream(content.clone())));

    let opened = UploadedFileAccess::new(storage)
        .open_stream("path")
        .unwrap();

    assert!(stream.same(&opened));
}
