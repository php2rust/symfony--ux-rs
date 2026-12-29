//! Port of `UploadProgressTest`.
//!
//! Upstream: symfony/ux-upload tests/Upload/UploadProgressTest.php

use rstest::rstest;
use symfony_ux_upload::upload::UploadProgress;

#[rstest]
fn testConstructorSetsAllProperties() {
    let progress = UploadProgress {
        upload_id: "upload-123".to_owned(),
        stored_chunks: 3,
        total_chunks: 5,
        percent_complete: 60,
        chunk_indices: vec![0, 1, 2],
    };

    assert_eq!(progress.get_upload_id(), "upload-123");
    assert_eq!(progress.get_stored_chunks(), 3);
    assert_eq!(progress.get_total_chunks(), 5);
    assert_eq!(progress.get_percent_complete(), 60);
    assert_eq!(progress.get_chunk_indices(), [0, 1, 2]);
}
