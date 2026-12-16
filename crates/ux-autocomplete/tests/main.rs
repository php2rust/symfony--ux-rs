//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod browser;
mod dependency_injection;
mod fixtures;
mod foundry;
mod functional;
mod integration;
mod kernel_controllers;
mod kernel_recorded;
mod kernel_services;
mod test_kernel;
mod unit;

/// The compiled templates (`build.rs`).
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}
