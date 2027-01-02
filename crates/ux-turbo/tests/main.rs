//! The ported upstream tests.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure"
)]

mod bridge;
#[cfg(feature = "doctrine-orm")]
mod broadcaster;
mod compiler;
mod dependency_injection;
#[cfg(feature = "doctrine-orm")]
mod doctrine;
mod helper;
mod kernel_templates;
mod named_functions_test;
mod request;
mod test_kernel;
mod turbo_frame_request_test;
mod twig;

/// The templates build.rs compiles.
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}
