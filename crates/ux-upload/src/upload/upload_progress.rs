//! Port of `UploadProgress`: how much of an upload is stored.
//!
//! Upstream: symfony/ux-upload src/Upload/UploadProgress.php

/// `UploadProgress`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadProgress {
    /// `$uploadId`.
    pub upload_id: String,
    /// `$storedChunks`.
    pub stored_chunks: i64,
    /// `$totalChunks`.
    pub total_chunks: i64,
    /// `$percentComplete`.
    pub percent_complete: i64,
    /// `$chunkIndices`.
    pub chunk_indices: Vec<i64>,
}

impl UploadProgress {
    /// `getUploadId()`.
    #[must_use]
    pub fn get_upload_id(&self) -> &str {
        &self.upload_id
    }

    /// `getStoredChunks()`.
    #[must_use]
    pub const fn get_stored_chunks(&self) -> i64 {
        self.stored_chunks
    }

    /// `getTotalChunks()`.
    #[must_use]
    pub const fn get_total_chunks(&self) -> i64 {
        self.total_chunks
    }

    /// `getPercentComplete()`.
    #[must_use]
    pub const fn get_percent_complete(&self) -> i64 {
        self.percent_complete
    }

    /// `getChunkIndices()`.
    #[must_use]
    pub fn get_chunk_indices(&self) -> &[i64] {
        &self.chunk_indices
    }
}
