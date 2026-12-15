//! Port of tests/CropperjsBundleTest.php.
//!
//! Upstream: symfony/ux-cropperjs tests/CropperjsBundleTest.php

use rstest::rstest;
use symfony_dependency_injection::kernel::KernelInterface as _;

use crate::test_kernel::{Use, Which, kernel};

#[rstest]
#[case::empty(Which::Empty)]
#[case::framework(Which::Framework)]
#[case::twig(Which::Twig)]
fn testBootKernel(#[case] which: Which) {
    let kernel = kernel(which, Use::Boot);
    kernel.boot().unwrap();
    assert!(
        kernel
            .get_bundles()
            .iter()
            .any(|(name, _)| name == "CropperjsBundle")
    );
}
