//! Port of `PendingUploadTest`.
//!
//! Upstream: symfony/ux-upload tests/Upload/PendingUploadTest.php

use rstest::rstest;
use symfony_ux_upload::upload::PendingUpload;

#[rstest]
fn testConstructorSetsAllProperties() {
    let pending = PendingUpload {
        upload_id: "upload-abc-123".to_owned(),
        filename: "document.pdf".into(),
        file_size: 1_000_000,
        mime_type: "application/pdf".into(),
        total_chunks: 5,
        chunk_size: 200_000,
        compression: true,
        parallel: 3,
    };

    assert_eq!(pending.get_id(), "upload-abc-123");
    assert_eq!(pending.get_upload_id(), "upload-abc-123");
    assert_eq!(pending.get_filename(), "document.pdf");
    assert_eq!(pending.get_file_size(), 1_000_000);
    assert_eq!(pending.get_mime_type(), "application/pdf");
    assert_eq!(pending.get_total_chunks(), 5);
    assert_eq!(pending.get_chunk_size(), 200_000);
    assert!(pending.is_compression_enabled());
    assert_eq!(pending.get_parallel_chunks(), 3);
}
