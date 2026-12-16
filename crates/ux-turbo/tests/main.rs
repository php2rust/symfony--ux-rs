//! The ported upstream tests.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure"
)]

mod compiler;
mod dependency_injection;
mod helper;
mod turbo_frame_request_test;
mod twig;
