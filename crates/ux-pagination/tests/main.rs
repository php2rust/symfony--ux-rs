//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod navigation_test;
mod page_link_test;
mod pagination_url_generator_test;
mod support;

/// tests/Exception.
mod exception {
    mod exception_interface_test;
    mod exception_value_test;
    mod out_of_range_page_exception_test;
}
