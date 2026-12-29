//! Port of `UploadFailedEvent`: an upload could not be completed.
//!
//! Upstream: symfony/ux-upload src/Event/UploadFailedEvent.php

use symfony_event_dispatcher_contracts::Event;

use super::event_object;
use crate::exception::Error;

/// `UploadFailedEvent`.
#[derive(Debug)]
pub struct UploadFailedEvent {
    event: Event,
    upload_id: String,
    error: Error,
}

event_object!(UploadFailedEvent, "UploadFailedEvent");

impl UploadFailedEvent {
    /// `new UploadFailedEvent($uploadId, $error)`.
    #[must_use]
    pub fn new(upload_id: impl Into<String>, error: Error) -> Self {
        Self {
            event: Event::new(),
            upload_id: upload_id.into(),
            error,
        }
    }

    /// `getUploadId()`.
    #[must_use]
    pub fn get_upload_id(&self) -> &str {
        &self.upload_id
    }

    /// `getError()`.
    #[must_use]
    pub const fn get_error(&self) -> &Error {
        &self.error
    }
}
