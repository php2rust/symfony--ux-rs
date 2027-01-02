//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod chart_extension_test;
mod chartjs_bundle_test;
mod chartjs_extension_asset_mapper_test;
mod kernel_recorded;
mod named_functions_test;
mod test_kernel;
