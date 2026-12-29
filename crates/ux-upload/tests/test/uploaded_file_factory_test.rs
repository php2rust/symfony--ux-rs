//! Port of `UploadedFileFactoryTest`.
//!
//! Upstream: symfony/ux-upload tests/Test/UploadedFileFactoryTest.php

use std::sync::Arc;

use php_value::datetime::{DateTimeImmutable, TimeZone};
use rstest::rstest;
use symfony_ux_upload::storage::InMemoryStorage;
use symfony_ux_upload::test::UploadedFileFactory;

use crate::helpers::contents;

#[rstest]
fn testCreatesAReadableDeterministicUploadWithSecurityContext() {
    let storage = Arc::new(InMemoryStorage::new(None).unwrap());
    let id = "a".repeat(32);
    let factory = UploadedFileFactory {
        id: id.clone(),
        uploader: "documents".to_owned(),
        original_name: "report.csv".to_owned(),
        mime_type: "text/csv".to_owned(),
        size: 7,
        owner_id: Some("user-1".to_owned()),
        tenant_id: Some("tenant-1".to_owned()),
        field_name: Some("document.file".to_owned()),
    };
    let upload = factory.create(Some(storage), b"a,b,c,d").unwrap();

    assert_eq!(upload.get_id(), id);
    assert_eq!(upload.get_uploader_name(), "documents");
    assert_eq!(upload.get_client_original_name(), "report.csv");
    assert_eq!(upload.get_mime_type(), "text/csv");
    assert_eq!(upload.get_size(), 7);
    assert_eq!(upload.get_owner_id(), Some("user-1"));
    assert_eq!(upload.get_tenant_id(), Some("tenant-1"));
    assert_eq!(upload.get_field_name(), Some("document.file"));
    assert!(upload.get_storage_path().ends_with(&format!("-{id}.csv")));
    assert_eq!(contents(&upload.open_stream().unwrap()), b"a,b,c,d");
}

#[rstest]
fn testCreatesAnExtensionlessUploadWithInternalStorage() {
    let factory = UploadedFileFactory {
        original_name: "LICENSE".to_owned(),
        ..UploadedFileFactory::default()
    };
    let upload = factory.create(None, b"text").unwrap();

    let path = upload.get_storage_path();
    assert!(path.ends_with("-0123456789abcdef0123456789abcdef"));
    // 2030-01-01T00:00:00+00:00
    let date = DateTimeImmutable::from_timestamp(1_893_456_000, 0, TimeZone::Utc);
    assert!(!upload.is_expired(Some(&date)));
}
