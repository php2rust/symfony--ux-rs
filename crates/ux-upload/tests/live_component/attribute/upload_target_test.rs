//! Port of `UploadTargetTest`.
//!
//! Upstream: symfony/ux-upload tests/LiveComponent/Attribute/UploadTargetTest.php

use rstest::rstest;
use symfony_ux_upload::live_component::UploadTarget;

#[track_caller]
fn assert_empty(uploader: Option<&str>, field: Option<&str>) {
    let error = UploadTarget::new(uploader, field).unwrap_err();
    assert_eq!(error.class(), Some("InvalidArgumentException"));
    assert!(error.message().contains("cannot be empty"), "{error}");
}

#[rstest]
fn testRejectsAnEmptyUploaderName() {
    assert_empty(Some(""), None);
}

#[rstest]
fn testRejectsAnEmptyFieldName() {
    assert_empty(None, Some(""));
}
