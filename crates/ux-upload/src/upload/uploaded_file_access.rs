//! Port of `UploadedFileAccess`: the bytes of a completed temporary upload.
//!
//! Upstream: symfony/ux-upload src/Upload/UploadedFileAccess.php

use std::fmt;
use std::sync::Arc;

use php_value::stream::{Resource, temp_stream};

use crate::exception::Result;
use crate::storage::{Content, StorageInterface};

/// `UploadedFileAccess`.
#[derive(Clone)]
pub struct UploadedFileAccess {
    storage: Arc<dyn StorageInterface>,
}

impl UploadedFileAccess {
    /// Whether both read one storage object.
    pub(crate) fn has_same_storage(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.storage, &other.storage)
    }

    /// `new UploadedFileAccess($storage)`.
    #[must_use]
    pub fn new(storage: Arc<dyn StorageInterface>) -> Self {
        Self { storage }
    }

    /// `openStream($path)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    pub fn open_stream(&self, path: &str) -> Result<Resource> {
        Ok(match self.storage.read(path)? {
            Content::Stream(stream) => stream,
            Content::Bytes(bytes) => temp_stream(&bytes),
        })
    }

    /// `delete($uploadId, $path)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    pub fn delete(&self, upload_id: &str, path: &str) -> Result<()> {
        self.storage.delete(path)?;
        self.storage.abort(upload_id)
    }
}

impl From<Arc<dyn StorageInterface>> for UploadedFileAccess {
    fn from(storage: Arc<dyn StorageInterface>) -> Self {
        Self::new(storage)
    }
}

impl fmt::Debug for UploadedFileAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadedFileAccess").finish_non_exhaustive()
    }
}
