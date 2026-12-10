//! Port of `Symfony\UX\LiveComponent\Test\Util`: the assertions on an
//! emitted event or a dispatched browser event.
//!
//! Upstream: none

pub mod assert_dispatched_event;
pub mod assert_emitted_event;

use std::error::Error as StdError;
use std::fmt;

use php_value::compare::loose_equals;
use php_value::{Key, PhpArray, Value};

/// PHPUnit's `AssertionFailedError`: an assertion that failed, with its
/// message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssertionFailedError {
    message: String,
}

impl AssertionFailedError {
    /// The failure, with the assertion's message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for AssertionFailedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl StdError for AssertionFailedError {}

/// `assertArrayHasKey($key, $data)` and `assertSame($value,
/// $data[$key])` for each entry of `subset`, with upstream's messages.
pub(crate) fn assert_subset(
    event_name: &str,
    subset: &PhpArray,
    data: &PhpArray,
) -> Result<(), AssertionFailedError> {
    for (key, value) in subset.iter() {
        let name = match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        let Some(actual) = data.get(key) else {
            return Err(AssertionFailedError::new(format!(
                "The expected event \"{event_name}\" data \"{name}\" does not exists\nFailed asserting that an array has the key '{name}'."
            )));
        };
        if !value.identical(actual) {
            return Err(AssertionFailedError::new(format!(
                "The event \"{event_name}\" data \"{name}\" is different than expected.\nFailed asserting that two values are identical."
            )));
        }
    }
    Ok(())
}

/// `assertEquals($expected, $data, $message)`.
pub(crate) fn assert_equals(
    expected: &PhpArray,
    data: &PhpArray,
    message: &str,
) -> Result<(), AssertionFailedError> {
    if loose_equals(&Value::Array(expected.clone()), &Value::Array(data.clone())) {
        Ok(())
    } else {
        Err(AssertionFailedError::new(format!(
            "{message}\nFailed asserting that two arrays are equal."
        )))
    }
}
