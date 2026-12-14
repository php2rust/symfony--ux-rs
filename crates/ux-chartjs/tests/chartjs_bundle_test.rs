//! Port of tests/ChartjsBundleTest.php.
//!
//! Upstream: symfony/ux-chartjs tests/ChartjsBundleTest.php

use symfony_dependency_injection::kernel::KernelInterface as _;

use crate::test_kernel::{Use, kernel};

#[test]
fn testBootKernel() {
    let kernel = kernel(Use::Boot);
    kernel.boot().unwrap();
    assert!(
        kernel
            .get_bundles()
            .iter()
            .any(|(name, _)| name == "ChartjsBundle")
    );
}
