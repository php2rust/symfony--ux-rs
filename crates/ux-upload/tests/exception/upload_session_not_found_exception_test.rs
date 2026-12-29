//! Port of `UploadSessionNotFoundExceptionTest`.
//!
//! Upstream: symfony/ux-upload tests/Exception/UploadSessionNotFoundExceptionTest.php

use rstest::rstest;
use symfony_ux_upload::exception::Error;

#[rstest]
fn testMessageNamesTheUploadSession() {
    let error = Error::UploadSessionNotFound("0123456789abcdef".to_owned());
    assert_eq!(
        error.message(),
        "Upload session \"0123456789abcdef\" not found or expired."
    );
}
