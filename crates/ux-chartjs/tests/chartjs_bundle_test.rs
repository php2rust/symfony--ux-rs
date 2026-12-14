//! Port of tests/ChartjsBundleTest.php.
//!
//! Upstream: symfony/ux-chartjs tests/ChartjsBundleTest.php

use rstest::rstest;

use crate::test_kernel::{booted_kernel, one_at_a_time};

#[rstest]
fn testBootKernel() {
    let _one = one_at_a_time();
    let kernel = booted_kernel("test", true).unwrap();
    kernel.boot().unwrap();
    assert!(
        kernel
            .get_bundles()
            .iter()
            .any(|(name, _)| name == "ChartjsBundle")
    );
}
