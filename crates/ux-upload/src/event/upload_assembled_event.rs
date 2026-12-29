//! Port of `UploadAssembledEvent`: a listener can refuse or replace the
//! assembled upload.
//!
//! Upstream: symfony/ux-upload src/Event/UploadAssembledEvent.php

use php_value::PhpArray;
use symfony_event_dispatcher_contracts::Event;

use super::event_object;
use crate::upload::UploadedFile;

/// `UploadAssembledEvent`.
#[derive(Debug)]
pub struct UploadAssembledEvent {
    event: Event,
    upload: UploadedFile,
    metadata: PhpArray,
}

event_object!(UploadAssembledEvent, "UploadAssembledEvent");

impl UploadAssembledEvent {
    /// `new UploadAssembledEvent($upload, $metadata)`.
    #[must_use]
    pub fn new(upload: UploadedFile, metadata: PhpArray) -> Self {
        Self {
            event: Event::new(),
            upload,
            metadata,
        }
    }

    /// `getUpload()`.
    #[must_use]
    pub const fn get_upload(&self) -> &UploadedFile {
        &self.upload
    }

    /// `setUpload($upload)`.
    pub fn set_upload(&mut self, upload: UploadedFile) {
        self.upload = upload;
    }

    /// `getMetadata()`.
    #[must_use]
    pub const fn get_metadata(&self) -> &PhpArray {
        &self.metadata
    }
}
