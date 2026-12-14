//! The tests, built as one binary: each `tests/*.rs` file is a module;
//! the shared helpers are here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod attribution_control_options_test;
mod leaflet_options_test;
mod leaflet_renderer_factory_test;
mod leaflet_renderer_test;
mod tile_layer_test;
mod zoom_control_options_test;

use php_value::{PhpArray, Value};

/// `assertSame($expected, $actual)` on arrays.
///
/// # Panics
///
/// When the arrays are not identical.
pub fn assert_same(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(actual.clone())),
        "expected {expected:#?}\nactual {actual:#?}"
    );
}
