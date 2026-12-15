//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod assert_test;
mod support;

/// tests/Dependency.
mod dependency {
    mod constraint_version_test;
    mod dependency_parser_test;
    mod importmap_package_dependency_test;
    mod npm_package_dependency_test;
    mod php_package_dependency_test;
    mod recipe_dependency_test;
}
