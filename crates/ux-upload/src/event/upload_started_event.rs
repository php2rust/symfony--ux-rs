//! Port of `UploadStartedEvent`: a session is open.
//!
//! Upstream: symfony/ux-upload src/Event/UploadStartedEvent.php

use php_value::PhpString;
use symfony_event_dispatcher_contracts::Event;

use super::event_object;
use crate::upload::PendingUpload;

/// `UploadStartedEvent`.
#[derive(Debug)]
pub struct UploadStartedEvent {
    event: Event,
    upload: PendingUpload,
    upload_url: Option<String>,
}

event_object!(UploadStartedEvent, "UploadStartedEvent");

impl UploadStartedEvent {
    /// `new UploadStartedEvent(…)`: the session, and the URL that takes its
    /// chunks.
    #[must_use]
    pub fn new(upload: PendingUpload, upload_url: Option<String>) -> Self {
        Self {
            event: Event::new(),
            upload,
            upload_url,
        }
    }

    /// `getUploadId()`.
    #[must_use]
    pub fn get_upload_id(&self) -> &str {
        &self.upload.upload_id
    }

    /// `getFilename()`.
    #[must_use]
    pub const fn get_filename(&self) -> &PhpString {
        &self.upload.filename
    }

    /// `getFileSize()`.
    #[must_use]
    pub const fn get_file_size(&self) -> i64 {
        self.upload.file_size
    }

    /// `getMimeType()`.
    #[must_use]
    pub const fn get_mime_type(&self) -> &PhpString {
        &self.upload.mime_type
    }

    /// `getTotalChunks()`.
    #[must_use]
    pub const fn get_total_chunks(&self) -> i64 {
        self.upload.total_chunks
    }

    /// `getUploadUrl()`.
    #[must_use]
    pub fn get_upload_url(&self) -> Option<&str> {
        self.upload_url.as_deref()
    }

    /// `getChunkSize()`.
    #[must_use]
    pub const fn get_chunk_size(&self) -> i64 {
        self.upload.chunk_size
    }

    /// `isCompressionEnabled()`.
    #[must_use]
    pub const fn is_compression_enabled(&self) -> bool {
        self.upload.compression
    }

    /// `getParallelChunks()`.
    #[must_use]
    pub const fn get_parallel_chunks(&self) -> i64 {
        self.upload.parallel
    }
}
