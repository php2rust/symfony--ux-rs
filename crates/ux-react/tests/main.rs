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
mod react_bundle_test;
mod react_component_extension_test;
mod react_controller_loader_asset_compiler_test;
mod react_extension_asset_mapper_test;
mod react_replace_process_env_asset_compiler_test;
mod test_kernel;
