//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod kernel_recorded;
mod named_functions_test;
mod test_kernel;
mod vue_bundle_test;
mod vue_component_extension_test;
mod vue_controller_loader_asset_compiler_test;
mod vue_extension_asset_mapper_test;
