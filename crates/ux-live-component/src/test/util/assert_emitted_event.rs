//! Port of `Symfony\UX\LiveComponent\Test\Util\AssertEmittedEvent`.
//!
//! Upstream: symfony/ux-live-component src/Test/Util/AssertEmittedEvent.php

use php_value::PhpArray;

use super::{AssertionFailedError, assert_equals, assert_subset};

/// `final class AssertEmittedEvent`: an event a component emitted.
#[derive(Debug, Clone)]
pub struct AssertEmittedEvent {
    event_name: String,
    data: PhpArray,
}

impl AssertEmittedEvent {
    /// `new AssertEmittedEvent($testCase, $eventName, $data)`.
    #[must_use]
    pub fn new(event_name: &str, data: PhpArray) -> Self {
        Self {
            event_name: event_name.to_owned(),
            data,
        }
    }

    /// `withDataSubset($expectedEventData)`.
    ///
    /// # Errors
    ///
    /// A key that the data does not have, or a value that is not
    /// identical.
    pub fn with_data_subset(&self, expected: &PhpArray) -> Result<&Self, AssertionFailedError> {
        assert_subset(&self.event_name, expected, &self.data)?;
        Ok(self)
    }

    /// `withData($expectedEventData)`.
    ///
    /// # Errors
    ///
    /// Data that is not equal.
    pub fn with_data(&self, expected: &PhpArray) -> Result<(), AssertionFailedError> {
        assert_equals(
            expected,
            &self.data,
            &format!(
                "The event \"{}\" data is different than expected.",
                self.event_name
            ),
        )
    }
}
