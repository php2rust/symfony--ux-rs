//! Port of `StorageInterface`: a file storage that takes uploads in chunks.
//!
//! Upstream: symfony/ux-upload src/Storage/StorageInterface.php

use php_value::PhpArray;
use php_value::stream::Resource;

use super::{AssembledUpload, ChunkWriteResult};
use crate::exception::Result;
use crate::security::UploadContext;

/// The content of a file: PHP's `string|resource`.
#[derive(Debug, Clone)]
pub enum Content {
    /// A string.
    Bytes(Vec<u8>),
    /// A stream.
    Stream(Resource),
}

impl From<&str> for Content {
    fn from(content: &str) -> Self {
        Self::Bytes(content.as_bytes().to_vec())
    }
}

impl From<Vec<u8>> for Content {
    fn from(content: Vec<u8>) -> Self {
        Self::Bytes(content)
    }
}

impl From<Resource> for Content {
    fn from(content: Resource) -> Self {
        Self::Stream(content)
    }
}

/// `StorageInterface`. [`super::abstract_storage`] has what the storages of
/// this package share.
pub trait StorageInterface: Send + Sync {
    /// `write($path, $content)`.
    ///
    /// # Errors
    ///
    /// `StorageException` when the write fails.
    fn write(&self, path: &str, content: Content) -> Result<()>;

    /// `read($path)`.
    ///
    /// # Errors
    ///
    /// `StorageException` for a file that is not there or not readable.
    fn read(&self, path: &str) -> Result<Content>;

    /// `delete($path)`.
    ///
    /// # Errors
    ///
    /// `StorageException` when the file cannot be deleted.
    fn delete(&self, path: &str) -> Result<()>;

    /// `exists($path)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn exists(&self, path: &str) -> Result<bool>;

    /// `initiate($uploadId, $metadata)`: starts a session. The metadata has
    /// the keys `filename`, `fileSize`, `mimeType`, `totalChunks`, `hash`,
    /// `hashAlgorithm`, `ownerId`, `tenantId`, `field` and `createdAt`.
    ///
    /// # Errors
    ///
    /// `StorageException` when the session cannot start.
    fn initiate(&self, upload_id: &str, metadata: &PhpArray) -> Result<()>;

    /// `storeChunk($uploadId, $index, $data, $digest)`, with the lower-case
    /// SHA-256 digest of the data. A second write of the same chunk gives
    /// [`ChunkWriteResult::AlreadyPresent`]; the storage must refuse other
    /// data for a chunk that it has.
    ///
    /// # Errors
    ///
    /// `StorageException` when the chunk cannot be stored,
    /// `UploadSessionNotFoundException` without a session, and
    /// `InvalidArgumentException` for other data.
    fn store_chunk(
        &self,
        upload_id: &str,
        index: i64,
        data: &[u8],
        digest: &str,
    ) -> Result<ChunkWriteResult>;

    /// `listChunks($uploadId)`: the indices of the stored chunks, sorted.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn list_chunks(&self, upload_id: &str) -> Result<Vec<i64>>;

    /// `getMetadata($uploadId)`; `None` without a session.
    ///
    /// # Errors
    ///
    /// `StorageException` for metadata that is no map, and PHP's
    /// `\JsonException`.
    fn get_metadata(&self, upload_id: &str) -> Result<Option<PhpArray>>;

    /// `assemble($uploadId, $hashAlgorithm, $expiresAt)`: makes the file of
    /// the chunks. The size and the hash come from the same pass as the
    /// write, so the caller can check them without a read.
    ///
    /// # Errors
    ///
    /// `StorageException` for a missing chunk or a failed write.
    fn assemble(
        &self,
        upload_id: &str,
        hash_algorithm: Option<&str>,
        expires_at: Option<i64>,
    ) -> Result<AssembledUpload>;

    /// `completeSession($uploadId, $metadata)`: removes the chunks and
    /// keeps the metadata, so that a client can complete again.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn complete_session(&self, upload_id: &str, metadata: &PhpArray) -> Result<()>;

    /// `abort($uploadId)`: removes a session with its chunks.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn abort(&self, upload_id: &str) -> Result<()>;

    /// `countPendingByContext($context)`: the sessions of the owner and the
    /// tenant that are not completed, whatever their field.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn count_pending_by_context(&self, context: &UploadContext) -> Result<i64>;

    /// `isDistributed()`: whether several hosts share the storage. Such a
    /// storage needs a lock store that the hosts share too.
    fn is_distributed(&self) -> bool {
        false
    }
}
