//! The tests, built as one binary: one link instead of one per file.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    non_snake_case,
    reason = "test code; test names are PHPUnit's"
)]

mod dehydrated_props_test;
mod live_attributes_collection_test;
mod live_response_test;
mod model_binding_parser_test;
