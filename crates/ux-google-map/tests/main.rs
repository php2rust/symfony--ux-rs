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

mod google_options_test;
mod google_renderer_factory_test;
mod google_renderer_test;
mod option_control_position_test;
mod option_fullscreen_control_options_test;
mod option_gesture_handling_test;
mod option_map_type_control_options_test;
mod option_map_type_control_style_test;
mod option_street_view_control_options_test;
mod option_zoom_control_options_test;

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
