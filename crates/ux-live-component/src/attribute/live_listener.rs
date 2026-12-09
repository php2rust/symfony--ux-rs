//! Port of `Symfony\UX\LiveComponent\Attribute\LiveListener`: a
//! `LiveAction` that listens to an event (repeatable).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Attribute/LiveListener.php

/// `#[LiveListener($eventName)]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveListener {
    event_name: String,
}

impl LiveListener {
    /// `new LiveListener($eventName)`.
    #[must_use]
    pub fn new(event_name: &str) -> Self {
        Self {
            event_name: event_name.to_owned(),
        }
    }

    /// `getEventName()`.
    #[must_use]
    pub fn get_event_name(&self) -> &str {
        &self.event_name
    }
}
