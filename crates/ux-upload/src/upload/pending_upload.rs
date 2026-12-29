//! Port of `PendingUpload`: a session before the client sends the chunks.
//!
//! Upstream: symfony/ux-upload src/Upload/PendingUpload.php

use php_value::PhpString;

/// `PendingUpload`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingUpload {
    /// `$uploadId`.
    pub upload_id: String,
    /// `$filename`.
    pub filename: PhpString,
    /// `$fileSize`, in bytes.
    pub file_size: i64,
    /// `$mimeType`.
    pub mime_type: PhpString,
    /// `$totalChunks`.
    pub total_chunks: i64,
    /// `$chunkSize`, in bytes.
    pub chunk_size: i64,
    /// `$compression`.
    pub compression: bool,
    /// `$parallel`.
    pub parallel: i64,
}

impl PendingUpload {
    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.upload_id
    }

    /// `getUploadId()`.
    #[must_use]
    pub fn get_upload_id(&self) -> &str {
        &self.upload_id
    }

    /// `getFilename()`.
    #[must_use]
    pub const fn get_filename(&self) -> &PhpString {
        &self.filename
    }

    /// `getFileSize()`.
    #[must_use]
    pub const fn get_file_size(&self) -> i64 {
        self.file_size
    }

    /// `getMimeType()`.
    #[must_use]
    pub const fn get_mime_type(&self) -> &PhpString {
        &self.mime_type
    }

    /// `getTotalChunks()`.
    #[must_use]
    pub const fn get_total_chunks(&self) -> i64 {
        self.total_chunks
    }

    /// `getChunkSize()`.
    #[must_use]
    pub const fn get_chunk_size(&self) -> i64 {
        self.chunk_size
    }

    /// `isCompressionEnabled()`.
    #[must_use]
    pub const fn is_compression_enabled(&self) -> bool {
        self.compression
    }

    /// `getParallelChunks()`.
    #[must_use]
    pub const fn get_parallel_chunks(&self) -> i64 {
        self.parallel
    }
}
