//! Helpers the tests share: PHPUnit's `assertSame()` on PHP values and
//! `expectException()`.
//!
//! Upstream: none

use std::fmt::Debug;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php_value::compare::loose_equals;
use php_value::{Key, PhpArray, Value};
use symfony_ux_map::Error;
use symfony_ux_map::point::Point;

/// `assertSame($expected, $actual)` on arrays.
pub fn assert_same(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(actual.clone())),
        "expected {expected:#?}\nactual {actual:#?}"
    );
}

/// `assertSame($expected, $actual)` on values.
pub fn assert_same_value(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:#?}\nactual {actual:#?}"
    );
}

/// `$array[$key]`.
pub fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `$array[$key1][$key2]`.
pub fn get2(array: &PhpArray, key1: &str, key2: &str) -> Value {
    match get(array, key1) {
        Value::Array(inner) => get(&inner, key2),
        _ => Value::Null,
    }
}

/// `expectException($class)` and, when given,
/// `expectExceptionMessage($message)`: the message contains it.
pub fn expect_error<T: Debug>(result: Result<T, Error>, class: &str, message: Option<&str>) {
    let error = result.expect_err("an exception");
    assert!(
        error.is_instance_of(class),
        "{} is not a {class}: {}",
        error.class,
        error.message
    );
    if let Some(message) = message {
        assert!(
            error.message.contains(message),
            "{:?} does not contain {message:?}",
            error.message
        );
    }
}

/// `new Point($latitude, $longitude)`.
pub fn point(latitude: f64, longitude: f64) -> Point {
    Point::new(latitude, longitude).unwrap()
}

/// `assertEquals($expected, $actual)`: PHP's `==`.
pub fn assert_equals(expected: &Value, actual: &Value) {
    assert!(
        loose_equals(expected, actual),
        "expected {expected:#?}\nactual {actual:#?}"
    );
}

/// The lock the tests that change `MapOptionsNormalizer::$providers`
/// hold, since the table is global and tests run in parallel.
static PROVIDERS: Mutex<()> = Mutex::new(());

/// Takes the providers lock (also after a test panicked with it).
#[expect(
    clippy::disallowed_methods,
    reason = "a test that panicked leaves the providers table valid"
)]
pub fn providers_lock() -> MutexGuard<'static, ()> {
    PROVIDERS.lock().unwrap_or_else(PoisonError::into_inner)
}
