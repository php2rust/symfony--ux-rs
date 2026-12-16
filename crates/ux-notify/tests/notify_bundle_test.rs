//! Port of tests/NotifyBundleTest.php.
//!
//! Upstream: symfony/ux-notify tests/NotifyBundleTest.php

use symfony_dependency_injection::kernel::KernelInterface as _;

use crate::test_kernel::{Use, kernel};

#[test]
fn testBootKernel() {
    let kernel = kernel(Use::Boot, "mercure.hub.default");
    kernel.boot().unwrap();
    assert!(
        kernel
            .get_bundles()
            .iter()
            .any(|(name, _)| name == "NotifyBundle")
    );
}
