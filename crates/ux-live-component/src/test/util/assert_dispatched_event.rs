//! Port of `Symfony\UX\LiveComponent\Test\Util\AssertDispatchedEvent`.
//!
//! Upstream: symfony/ux-live-component src/Test/Util/AssertDispatchedEvent.php

use php_value::PhpArray;

use super::{AssertionFailedError, assert_equals, assert_subset};

/// `final class AssertDispatchedEvent`: a browser event a component
/// dispatched.
#[derive(Debug, Clone)]
pub struct AssertDispatchedEvent {
    event_name: String,
    payload: PhpArray,
}

impl AssertDispatchedEvent {
    /// `new AssertDispatchedEvent($testCase, $eventName, $payload)`.
    #[must_use]
    pub fn new(event_name: &str, payload: PhpArray) -> Self {
        Self {
            event_name: event_name.to_owned(),
            payload,
        }
    }

    /// `withPayloadSubset($expectedEventPayload)`.
    ///
    /// # Errors
    ///
    /// A key that the payload does not have, or a value that is not
    /// identical.
    pub fn with_payload_subset(&self, expected: &PhpArray) -> Result<&Self, AssertionFailedError> {
        assert_subset(&self.event_name, expected, &self.payload)?;
        Ok(self)
    }

    /// `withPayload($expectedEventPayload)`.
    ///
    /// # Errors
    ///
    /// A payload that is not equal.
    pub fn with_payload(&self, expected: &PhpArray) -> Result<(), AssertionFailedError> {
        assert_equals(
            expected,
            &self.payload,
            &format!(
                "The event \"{}\" payload is different than expected.",
                self.event_name
            ),
        )
    }
}
