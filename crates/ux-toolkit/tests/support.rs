//! Helpers of the tests: exception checks and PHP array literals.
//!
//! Upstream: none

use std::fmt::Debug;

use php_value::{Key, PhpArray, Value};
use symfony_ux_toolkit::Error;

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

/// The class `\InvalidArgumentException`.
pub const INVALID_ARGUMENT: &str = "InvalidArgumentException";

/// A PHP array literal: `[key => value, ...]`.
pub fn map<K: Into<Key>>(entries: impl IntoIterator<Item = (K, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// A PHP list of strings, as a value.
pub fn strings(items: &[&str]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|item| Value::from(*item))))
}
