//! Port of tests/UxTranslatorBundleTest.php.
//!
//! Upstream: symfony/ux-translator tests/UxTranslatorBundleTest.php

use rstest::rstest;
use symfony_dependency_injection::kernel::KernelInterface as _;

use crate::test_kernel::{Use, Which, kernel, one_at_a_time};

#[rstest]
#[case::empty(Which::Empty)]
#[case::framework(Which::Framework)]
fn testBootKernel(#[case] which: Which) {
    let _guard = one_at_a_time();
    let kernel = kernel(which, Use::Boot);
    kernel.boot().unwrap();
    assert!(
        kernel
            .get_bundles()
            .iter()
            .any(|(name, _)| name == "UxTranslatorBundle")
    );
}
