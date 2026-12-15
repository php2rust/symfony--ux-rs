//! Helpers of the tests: PHP array literals and exception checks.
//!
//! Upstream: none

use std::fmt::Debug;

use php_value::{Key, PhpArray, Value};
use symfony_ux_image::Error;

/// A PHP array literal: `[key => value, ...]`.
pub fn map<K: Into<Key>>(entries: impl IntoIterator<Item = (K, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// A PHP array literal as a value.
pub fn map_value<K: Into<Key>>(entries: impl IntoIterator<Item = (K, Value)>) -> Value {
    Value::Array(map(entries))
}

/// `int` value.
pub const fn int(value: i64) -> Value {
    Value::Int(value)
}

/// `string` value.
pub fn s(value: &str) -> Value {
    Value::from(value)
}

/// `expectException($class)` and `expectExceptionMessage($message)` (a
/// substring, as PHPUnit checks it).
#[track_caller]
pub fn assert_error<T: Debug>(result: Result<T, Error>, class: &str, message: &str) {
    let error = result.expect_err("an exception");
    assert!(error.is_a(class), "{error} is not a {class}");
    assert!(
        error.message().contains(message),
        "\"{}\" does not contain \"{message}\"",
        error.message()
    );
}

/// The class `Symfony\UX\Image\Exception\InvalidArgumentException`.
pub const INVALID_ARGUMENT: &str = "Symfony\\UX\\Image\\Exception\\InvalidArgumentException";
