//! Port of `UploadProgressEvent`: the storage has one more chunk.
//!
//! Upstream: symfony/ux-upload src/Event/UploadProgressEvent.php

use symfony_event_dispatcher_contracts::Event;

use super::event_object;
use crate::upload::UploadProgress;

/// `UploadProgressEvent`.
#[derive(Debug)]
pub struct UploadProgressEvent {
    event: Event,
    chunk_index: i64,
    progress: UploadProgress,
}

event_object!(UploadProgressEvent, "UploadProgressEvent");

impl UploadProgressEvent {
    /// `new UploadProgressEvent(…)`: the chunk that was stored, and the
    /// progress with it.
    #[must_use]
    pub fn new(chunk_index: i64, progress: UploadProgress) -> Self {
        Self {
            event: Event::new(),
            chunk_index,
            progress,
        }
    }

    /// `getUploadId()`.
    #[must_use]
    pub fn get_upload_id(&self) -> &str {
        &self.progress.upload_id
    }

    /// `getChunkIndex()`.
    #[must_use]
    pub const fn get_chunk_index(&self) -> i64 {
        self.chunk_index
    }

    /// `getTotalChunks()`.
    #[must_use]
    pub const fn get_total_chunks(&self) -> i64 {
        self.progress.total_chunks
    }

    /// `getPercentComplete()`.
    #[must_use]
    pub const fn get_percent_complete(&self) -> i64 {
        self.progress.percent_complete
    }

    /// `getStoredChunks()`.
    #[must_use]
    pub const fn get_stored_chunks(&self) -> i64 {
        self.progress.stored_chunks
    }

    /// `getChunkIndices()`.
    #[must_use]
    pub fn get_chunk_indices(&self) -> &[i64] {
        &self.progress.chunk_indices
    }
}
