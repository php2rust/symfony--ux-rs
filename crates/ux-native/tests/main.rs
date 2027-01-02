//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod command;
mod configuration;
mod configuration_builder_test;
mod configuration_compiler_pass_test;
mod event_listener;
mod fixtures;
mod functional;
mod kernel_recorded;
mod named_functions_test;
mod navigation;
mod navigation_kernel;
mod support;
mod test_kernel;
mod twig;
