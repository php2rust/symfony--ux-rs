//! Port of `UploadedFileTest`.
//!
//! Upstream: symfony/ux-upload tests/Upload/UploadedFileTest.php

use std::fs;
use std::path::Path;
use std::sync::Arc;

use php_value::clock::time;
use php_value::compare::loose_equals;
use php_value::datetime::{DateTimeImmutable, TimeZone};
use php_value::json::encode;
use php_value::ops::to_int;
use rstest::rstest;
use symfony_ux_upload::upload::{UploadedFile, UploadedFileAccess, UploadedFileArguments};

use crate::helpers::{NO_CALLS, StubStorage, assert_exception, contents};

const PATH: &str = ".tmp/completed/2000000000-0123456789abcdef0123456789abcdef.txt";

/// `new \DateTimeImmutable('2026-01-01T00:00:00+00:00')`.
const CREATED_AT: i64 = 1_767_225_600;

const fn date(timestamp: i64) -> DateTimeImmutable {
    DateTimeImmutable::from_timestamp(timestamp, 0, TimeZone::Offset(0))
}

fn arguments(access: Option<UploadedFileAccess>) -> UploadedFileArguments {
    UploadedFileArguments {
        id: "0123456789abcdef0123456789abcdef".to_owned(),
        uploader: "default".to_owned(),
        path: PATH.to_owned(),
        original_name: "document.txt".into(),
        mime_type: "text/plain".into(),
        size: 4,
        created_at: date(CREATED_AT),
        expires_at: date(CREATED_AT.max(time()) + 3600),
        checksum: None,
        checksum_algorithm: None,
        owner_id: None,
        tenant_id: None,
        field_name: None,
        access,
    }
}

fn upload(storage: &Arc<StubStorage>) -> UploadedFile {
    let access = UploadedFileAccess::new(Arc::<StubStorage>::clone(storage));
    UploadedFile::new(arguments(Some(access))).unwrap()
}

fn detached_upload() -> UploadedFile {
    UploadedFile::new(arguments(None)).unwrap()
}

/// `$upload->getPathname()`.
fn pathname(upload: &UploadedFile) -> String {
    String::from_utf8(upload.get_pathname().unwrap().to_vec()).unwrap()
}

#[rstest]
fn testMetadataAccessDoesNotReadStorage() {
    let storage = Arc::new(StubStorage::default());
    let upload = upload(&storage);

    assert_eq!(upload.get_client_original_name(), "document.txt");
    assert_eq!(upload.get_mime_type(), "text/plain");
    assert_eq!(upload.get_size(), 4);
    assert_eq!(upload.get_storage_path(), PATH);
    assert_eq!(upload.get_id(), "0123456789abcdef0123456789abcdef");
    assert_eq!(upload.get_uploader_name(), "default");
    assert_eq!(
        upload.get_created_at().format("Y-m-d\\TH:i:sP"),
        "2026-01-01T00:00:00+00:00"
    );
    assert!(upload.get_expires_at().timestamp() > upload.get_created_at().timestamp());
    assert_eq!(upload.get_checksum(), None);
    assert_eq!(upload.get_checksum_algorithm(), None);
    assert_eq!(upload.get_owner_id(), None);
    assert_eq!(upload.get_tenant_id(), None);
    assert_eq!(upload.get_field_name(), None);
    assert_eq!(storage.calls(), NO_CALLS);
}

#[rstest]
fn testOpenStreamPerformsTheExplicitRead() {
    let storage = StubStorage::reading("data");
    let stream = upload(&storage).open_stream().unwrap();

    assert_eq!(contents(&stream), b"data");
    assert_eq!(storage.calls(), [format!("read({PATH})")]);
}

#[rstest]
fn testDeleteRemovesOnlyTheTemporaryObject() {
    let storage = Arc::new(StubStorage::default());

    upload(&storage).delete().unwrap();

    let abort = "abort(0123456789abcdef0123456789abcdef)".to_owned();
    let mut calls = storage.calls();
    calls.sort();
    assert_eq!(calls, [abort, format!("delete({PATH})")]);
}

#[rstest]
fn testJsonEncodingDoesNotExposeStoragePathOrSecurityContext() {
    let upload = upload(&Arc::new(StubStorage::default()));

    let encoded = encode(&upload.value(), 0, 512).unwrap();

    let encoded = encoded.json.unwrap();
    assert!(!encoded.contains(".tmp/completed"));
    assert!(!encoded.contains("ownerId"));
    assert!(!encoded.contains("tenantId"));
}

#[rstest]
fn testExpiredUploadCannotBeRead() {
    let storage = Arc::new(StubStorage::default());
    let access = UploadedFileAccess::new(Arc::<StubStorage>::clone(&storage));
    let upload = UploadedFile::new(UploadedFileArguments {
        path: ".tmp/completed/1000000000-0123456789abcdef0123456789abcdef.txt".to_owned(),
        // 2000-01-01T00:00:00+00:00 and 2001-01-01T00:00:00+00:00
        created_at: date(946_684_800),
        expires_at: date(978_307_200),
        ..arguments(Some(access))
    });

    assert_exception(
        upload.unwrap().open_stream(),
        "UploadException",
        "has expired",
    );
    assert_eq!(storage.calls(), NO_CALLS);
}

#[rstest]
fn testDetachedUploadCannotBeReadOrDeleted() {
    let upload = detached_upload();

    assert_exception(upload.open_stream(), "UploadException", "detached");
    assert_exception(upload.delete(), "UploadException", "detached");
}

#[rstest]
fn testWithMimeTypePreservesMetadataAndAccess() {
    let upload = upload(&StubStorage::reading("data"));
    let upload = upload.with_mime_type("text/csv").unwrap();

    assert_eq!(upload.get_mime_type(), "text/csv");
    assert_eq!(upload.get_client_original_name(), "document.txt");
    assert_eq!(contents(&upload.open_stream().unwrap()), b"data");
}

#[rstest]
fn testIsAnHttpFoundationUploadedFile() {
    const HTTP_UPLOADED_FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\UploadedFile";
    let storage = Arc::new(StubStorage::default());
    let upload = upload(&storage);

    let value = upload.clone().value();
    let object = value.as_object().unwrap();
    assert!(object.instance_of(HTTP_UPLOADED_FILE));
    let call = |method| object.call_method(method, &[]).unwrap().unwrap();
    assert!(call("isValid").is_truthy());
    // \UPLOAD_ERR_OK
    assert_eq!(to_int(&call("getError")), 0);
    assert_eq!(upload.get_client_original_name(), "document.txt");
    assert_eq!(upload.get_client_original_extension(), "txt");
    assert_eq!(upload.get_client_mime_type(), "text/plain");
    assert_eq!(upload.get_mime_type(), "text/plain");
    assert_eq!(upload.get_size(), 4);
    assert_eq!(storage.calls(), NO_CALLS);
}

#[rstest]
fn testThePathIsLoadedFromStorageOnceWhenRequested() {
    let storage = StubStorage::reading("data");
    let upload = upload(&storage);

    assert_eq!(fs::read(pathname(&upload)).unwrap(), b"data");
    let real_path = String::from_utf8(upload.get_real_path().unwrap().unwrap()).unwrap();
    assert_eq!(fs::read(real_path).unwrap(), b"data");
    let value = upload.clone().value();
    let path = value.as_object().unwrap().to_php_string().unwrap();
    assert_eq!(fs::read(path.to_str().unwrap()).unwrap(), b"data");
    assert_eq!(upload.get_content().unwrap(), b"data");
    assert_eq!(storage.calls().len(), 1);
}

#[rstest]
fn testMoveWritesTheStoredBytesToTheTarget() {
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path().join("move").to_str().unwrap().to_owned();

    let moved = upload(&StubStorage::reading("data"))
        .move_to(directory.as_bytes(), Some(b"final.txt"))
        .unwrap();

    let target = Path::new(&directory).join("final.txt");
    let pathname = String::from_utf8(moved.get_pathname().to_vec()).unwrap();
    assert_eq!(Path::new(&pathname), target);
    assert_eq!(fs::read(target).unwrap(), b"data");
}

#[rstest]
fn testMoveStreamsTheStoredBytesWithoutTheLocalCopy() {
    let storage = StubStorage::reading("data");
    let upload = upload(&storage);
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().to_str().unwrap();

    upload
        .move_to(target.as_bytes(), Some(b"final.txt"))
        .unwrap();

    assert_eq!(
        fs::read(directory.path().join("final.txt")).unwrap(),
        b"data"
    );
    assert_eq!(storage.calls().len(), 1);
    // The local file was empty: its first use reads the storage.
    pathname(&upload);
    assert_eq!(storage.calls().len(), 2);
}

#[rstest]
fn testMoveTakesTheLocalCopyOnceItExists() {
    let storage = StubStorage::reading("data");
    let upload = upload(&storage);
    let local_path = pathname(&upload);
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().to_str().unwrap();

    upload
        .move_to(target.as_bytes(), Some(b"final.txt"))
        .unwrap();

    assert_eq!(
        fs::read(directory.path().join("final.txt")).unwrap(),
        b"data"
    );
    assert!(!Path::new(&local_path).exists());
    assert_eq!(storage.calls().len(), 1);
}

#[rstest]
fn testTheLocalFileIsRemovedWithTheUpload() {
    let upload = upload(&StubStorage::reading("data"));
    let path = pathname(&upload);
    assert!(Path::new(&path).exists());

    drop(upload);

    assert!(!Path::new(&path).exists());
}

#[rstest]
fn testACloneLoadsItsOwnLocalFile() {
    let upload = upload(&StubStorage::reading("data"));
    let clone = upload.duplicate().unwrap();
    let path = pathname(&clone);
    drop(upload);

    assert_eq!(fs::read(path).unwrap(), b"data");
}

#[rstest]
fn testTwoValuesOfTheSameUploadAreEqual() {
    let upload = detached_upload();
    let with = |mime_type| upload.with_mime_type(mime_type).unwrap().value();

    let value = upload.clone().value();
    assert!(loose_equals(&value, &with("text/plain")));
    assert!(!loose_equals(&value, &with("text/csv")));
}

#[rstest]
fn testADetachedUploadHasNoLocalFile() {
    assert_exception(
        detached_upload().get_pathname(),
        "UploadException",
        "detached",
    );
}

#[rstest]
#[case("", 1, "non-empty")]
#[case("id", -1, "negative")]
fn testConstructorRejectsInvalidMetadata(
    #[case] id: &str,
    #[case] size: i64,
    #[case] message: &str,
) {
    let error = UploadedFile::new(UploadedFileArguments {
        id: id.to_owned(),
        size,
        ..arguments(None)
    });

    let error = error.expect_err("an exception");
    assert!(error.message().contains(message), "{error}");
}

#[rstest]
fn testConstructorRejectsInvalidDatesAndPartialChecksum() {
    let error = UploadedFile::new(UploadedFileArguments {
        expires_at: date(CREATED_AT),
        ..arguments(None)
    });
    let error = error.expect_err("an exception");
    assert!(error.message().contains("expire after"), "{error}");

    let error = UploadedFile::new(UploadedFileArguments {
        checksum: Some("abc".to_owned()),
        ..arguments(None)
    });
    let error = error.expect_err("an exception");
    assert!(error.message().contains("provided together"), "{error}");
}
