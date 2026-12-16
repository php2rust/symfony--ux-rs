//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod dependency_injection;
mod fixtures;
mod foundry;
mod integration;
mod kernel_recorded;
mod test_kernel;
mod unit;

/// The compiled templates (`build.rs`).
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}
