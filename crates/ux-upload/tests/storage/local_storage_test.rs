//! Port of `LocalStorageTest`. The tests that replace a native PHP function
//! or a method of the `Filesystem` have no counterpart.
//!
//! Upstream: symfony/ux-upload tests/Storage/LocalStorageTest.php

use std::fs;
use std::path::Path;
use std::sync::Arc;

use php_value::clock::time;
use php_value::{PhpString, php_array};
use rstest::{fixture, rstest};
use symfony_lock::LockInterface as _;
use symfony_lock::lock_factory::LockFactory;
use symfony_lock::store::FlockStore;
use symfony_ux_upload::storage::{
    LocalStorage, PrunableStorageInterface as _, StorageInterface as _,
};
use tempfile::TempDir;

#[fixture]
fn temp_dir() -> TempDir {
    tempfile::tempdir().unwrap()
}

/// `new LocalStorage($directory, $directory.$tempDir, …, $lockFactory)`.
fn storage(directory: &Path, temp_dir: &str, factory: Option<LockFactory>) -> LocalStorage {
    let directory = directory.to_str().unwrap();
    LocalStorage::new(directory, format!("{directory}/{temp_dir}"), None, factory).unwrap()
}

#[cfg(unix)]
#[rstest]
fn testReadThrowsWhenFileCannotBeOpened(temp_dir: TempDir) {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt as _;

    let storage = storage(temp_dir.path(), ".tmp", None);
    storage.write("unreadable.txt", "content".into()).unwrap();
    let path = temp_dir.path().join("unreadable.txt");
    fs::set_permissions(&path, Permissions::from_mode(0o000)).unwrap();
    if fs::read(&path).is_ok() {
        // The group "not-root": root can read every file.
        return;
    }

    let error = storage.read("unreadable.txt").err().expect("an exception");
    assert!(error.message().contains("Cannot open file for reading"));
}

#[rstest]
fn testInitiateLeavesNothingWhenTheMetadataCannotBeEncoded(temp_dir: TempDir) {
    let storage = storage(temp_dir.path(), ".tmp", None);
    let filename = PhpString::from(b"\xff".to_vec());
    let metadata = php_array! { "filename" => filename, "totalChunks" => 1 };

    let error = storage.initiate("invalid-metadata", &metadata).unwrap_err();
    assert_eq!(error.class(), Some("JsonException"));

    // glob() does not list the names that start with a dot.
    let entries = fs::read_dir(temp_dir.path().join(".tmp"));
    let mut names = entries
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap());
    assert!(names.all(|name| name.starts_with('.')));
}

#[rstest]
fn testGetDirectoryReturnsConfiguredPath(temp_dir: TempDir) {
    let storage = storage(temp_dir.path(), ".tmp", None);
    assert_eq!(storage.get_directory(), temp_dir.path().to_str().unwrap());
}

#[rstest]
fn testPruneSkipsAnUploadWhoseLifecycleLockIsHeld(temp_dir: TempDir) {
    let lock_factory = || LockFactory::new(Arc::new(FlockStore::new(None).unwrap()));
    let storage = storage(temp_dir.path(), ".tmp-lock", Some(lock_factory()));
    let upload_id = "active-upload";
    let metadata = php_array! {
        "filename" => "active.txt",
        "createdAt" => time() - 7200,
        "totalChunks" => 1,
    };
    storage.initiate(upload_id, &metadata).unwrap();

    let resource = format!("ux_upload_lifecycle_{upload_id}");
    let lock = lock_factory().create_lock(&resource, None, true);
    assert!(lock.acquire(false).unwrap());

    storage.prune(3600).unwrap();
    assert!(storage.get_metadata(upload_id).unwrap().is_some());

    lock.release().unwrap();
    storage.prune(3600).unwrap();
    assert!(storage.get_metadata(upload_id).unwrap().is_none());
}
