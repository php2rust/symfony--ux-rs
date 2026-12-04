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

mod icon_renderer_test;
mod icon_test;
mod in_memory_icon_registry_test;
mod util;
mod ux_icon_runtime_test;

use php_value::{PhpArray, Value};

/// A PHP array with string keys and string values.
fn strings(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(*k, Value::from(*v));
    }
    array
}

/// A PHP array with string keys.
fn array(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(k, v);
    }
    array
}
