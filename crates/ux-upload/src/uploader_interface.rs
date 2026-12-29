//! Port of `UploaderInterface`.
//!
//! Upstream: symfony/ux-upload src/UploaderInterface.php

use crate::exception::Result;
use crate::policy::UploadPolicy;
use crate::security::UploadContext;
use crate::upload::{PendingUpload, UploadProgress, UploadedFile};

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\UploaderInterface";

/// `getConfig()`: the limits and the chunk size, for the client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploaderConfig {
    /// `max_size`, in bytes; 0 is no limit.
    pub max_size: i64,
    /// `allowed_types`; an empty list allows all types.
    pub allowed_types: Vec<String>,
    /// `chunk_size`, in bytes.
    pub chunk_size: i64,
    /// `integrity_algorithm`.
    pub integrity_algorithm: String,
    /// `compression`.
    pub compression: bool,
}

/// What a client declares about a file before it sends the bytes.
#[derive(Debug, Clone, Copy, Default)]
pub struct NewUpload<'a> {
    /// `$filename`.
    pub filename: &'a [u8],
    /// `$fileSize`, in bytes.
    pub file_size: i64,
    /// `$mimeType`.
    pub mime_type: &'a [u8],
    /// `$hash` of the file.
    pub hash: Option<&'a str>,
    /// `$hashAlgorithm`.
    pub hash_algorithm: Option<&'a str>,
    /// `$context`; `None` is a context without an owner.
    pub context: Option<&'a UploadContext>,
    /// `$policy`.
    pub policy: Option<&'a UploadPolicy>,
}

/// The bytes of one request.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChunkData<'a> {
    /// `$chunkData`.
    pub data: &'a [u8],
    /// `$digest`: the SHA-256 digest of the bytes without compression.
    pub digest: Option<&'a str>,
    /// `$compressed`: whether the request declares gzip. The uploader never
    /// looks at the bytes for it.
    pub compressed: bool,
}

impl<'a> ChunkData<'a> {
    /// Bytes without a digest and without compression.
    #[must_use]
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            digest: None,
            compressed: false,
        }
    }
}

/// `UploaderInterface`.
#[expect(
    clippy::missing_errors_doc,
    reason = "each method gives the exceptions of the package, and what the storage and the listeners throw"
)]
pub trait UploaderInterface: Send + Sync {
    /// `getName()`: the name in the configuration.
    fn get_name(&self) -> &str;

    /// `getConfig()`.
    fn get_config(&self) -> &UploaderConfig;

    /// `initializeUpload(…)`: opens a session with a new ID.
    fn initialize_upload(&self, upload: NewUpload<'_>) -> Result<PendingUpload>;

    /// `uploadDirect(…)`: takes a file that is not larger than one chunk.
    fn upload_direct(&self, upload: NewUpload<'_>, data: ChunkData<'_>) -> Result<UploadedFile>;

    /// `storeChunk($uploadId, $chunkIndex, …)`.
    fn store_chunk(&self, upload_id: &str, chunk_index: i64, chunk: ChunkData<'_>) -> Result<()>;

    /// `completeUpload($uploadId)`: makes the file of the chunks.
    fn complete_upload(&self, upload_id: &str) -> Result<UploadedFile>;

    /// `cancelUpload($uploadId)`: closes the session and removes the chunks.
    fn cancel_upload(&self, upload_id: &str) -> Result<()>;

    /// `getProgress($uploadId)`.
    fn get_progress(&self, upload_id: &str) -> Result<UploadProgress>;
}
