//! Port of `AbstractStorageTest`.
//!
//! Upstream: symfony/ux-upload tests/Storage/AbstractStorageTest.php

use rstest::rstest;
use symfony_ux_upload::storage::InMemoryStorage;

#[rstest]
#[case::absolute_path("/absolute")]
#[case::empty("")]
#[case::only_a_slash("/")]
#[case::parent_segment("uploads/../completed")]
#[case::nul_byte("uploads\0completed")]
fn testRejectsAnUnsafeCompletedPrefix(#[case] prefix: &str) {
    let error = InMemoryStorage::new(Some(prefix)).expect_err("an exception");
    assert_eq!(error.class(), Some("InvalidArgumentException"));
    assert!(error.message().contains("completed upload prefix"));
}
