//! Port of `UploadEventsTest`.
//!
//! Upstream: symfony/ux-upload tests/Event/UploadEventsTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_ux_upload::event::{
    UploadAssembledEvent, UploadFailedEvent, UploadProgressEvent, UploadStartedEvent,
};
use symfony_ux_upload::exception::Error;
use symfony_ux_upload::test::UploadedFileFactory;
use symfony_ux_upload::upload::{PendingUpload, UploadProgress};

use crate::helpers::{assert_same, assert_same_upload};

fn metadata() -> PhpArray {
    php_array! { "uploader" => "documents", "policyMaxSize" => 1024 }
}

#[rstest]
fn testAssembledEventExposesTheUploadAndSessionMetadata() {
    let upload = UploadedFileFactory::default()
        .create(None, b"data")
        .unwrap();
    let event = UploadAssembledEvent::new(upload.clone(), metadata());

    assert_same_upload(&upload, event.get_upload());
    assert_same(metadata(), event.get_metadata().clone());
}

#[rstest]
fn testAssembledEventUploadCanBeReplacedByAListener() {
    let factory = UploadedFileFactory {
        mime_type: "application/pdf".to_owned(),
        ..UploadedFileFactory::default()
    };
    let original = factory.create(None, b"data").unwrap();
    let corrected = original.with_mime_type("text/plain").unwrap();
    let mut event = UploadAssembledEvent::new(original, metadata());

    event.set_upload(corrected.clone());

    assert_same_upload(&corrected, event.get_upload());
    assert_eq!(event.get_upload().get_mime_type(), "text/plain");
    assert_same(metadata(), event.get_metadata().clone());
}

#[rstest]
fn testStartedEventExposesTheTransferContract() {
    let upload = PendingUpload {
        upload_id: "upload-1".to_owned(),
        filename: "report.csv".into(),
        file_size: 123,
        mime_type: "text/csv".into(),
        total_chunks: 3,
        chunk_size: 64,
        compression: true,
        parallel: 2,
    };
    let event = UploadStartedEvent::new(upload, Some("/upload/upload-1".to_owned()));

    assert_eq!(event.get_upload_id(), "upload-1");
    assert_eq!(event.get_filename(), "report.csv");
    assert_eq!(event.get_file_size(), 123);
    assert_eq!(event.get_mime_type(), "text/csv");
    assert_eq!(event.get_total_chunks(), 3);
    assert_eq!(event.get_upload_url(), Some("/upload/upload-1"));
    assert_eq!(event.get_chunk_size(), 64);
    assert!(event.is_compression_enabled());
    assert_eq!(event.get_parallel_chunks(), 2);
}

#[rstest]
fn testProgressEventExposesPersistedChunks() {
    let progress = UploadProgress {
        upload_id: "upload-1".to_owned(),
        stored_chunks: 3,
        total_chunks: 4,
        percent_complete: 75,
        chunk_indices: vec![0, 1, 2],
    };
    let event = UploadProgressEvent::new(2, progress);

    assert_eq!(event.get_upload_id(), "upload-1");
    assert_eq!(event.get_chunk_index(), 2);
    assert_eq!(event.get_total_chunks(), 4);
    assert_eq!(event.get_percent_complete(), 75);
    assert_eq!(event.get_stored_chunks(), 3);
    assert_eq!(event.get_chunk_indices(), [0, 1, 2]);
}

#[rstest]
fn testFailedEventPreservesTheOriginalError() {
    let error = Error::thrown("RuntimeException", "storage unavailable");
    let event = UploadFailedEvent::new("upload-1", error);

    assert_eq!(event.get_upload_id(), "upload-1");
    assert_eq!(event.get_error().class(), Some("RuntimeException"));
    assert_eq!(event.get_error().message(), "storage unavailable");
}
