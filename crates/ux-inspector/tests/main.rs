//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod asset_mapper_services;
mod configuration_test;
mod inject_inspector_listener_test;
mod inspector_kernel;
mod inspector_test;
mod kernel_recorded;
mod support;
mod ux_inspector_extension_test;
