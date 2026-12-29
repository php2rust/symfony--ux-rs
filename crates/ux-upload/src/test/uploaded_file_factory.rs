//! Port of `UploadedFileFactory`: completed uploads with known values.
//!
//! Upstream: symfony/ux-upload src/Test/UploadedFileFactory.php

use std::sync::Arc;

use php_value::datetime::{DateTimeImmutable, TimeZone};
use php_value::path::pathinfo_extension;

use crate::exception::Result;
use crate::storage::{Content, InMemoryStorage, StorageInterface};
use crate::upload::{UploadedFile, UploadedFileAccess, UploadedFileArguments};

/// 2026-01-01T12:00:00+00:00.
const CREATED_AT: i64 = 1_767_268_800;
/// 2036-01-01T12:00:00+00:00.
const EXPIRES_AT: i64 = 2_082_801_600;

/// `UploadedFileFactory`, with its constructor arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadedFileFactory {
    /// `$id`.
    pub id: String,
    /// `$uploader`.
    pub uploader: String,
    /// `$originalName`.
    pub original_name: String,
    /// `$mimeType`.
    pub mime_type: String,
    /// `$size`.
    pub size: i64,
    /// `$ownerId`.
    pub owner_id: Option<String>,
    /// `$tenantId`.
    pub tenant_id: Option<String>,
    /// `$fieldName`.
    pub field_name: Option<String>,
}

impl Default for UploadedFileFactory {
    fn default() -> Self {
        Self {
            id: "0123456789abcdef0123456789abcdef".to_owned(),
            uploader: "default".to_owned(),
            original_name: "document.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            size: 4,
            owner_id: None,
            tenant_id: None,
            field_name: None,
        }
    }
}

impl UploadedFileFactory {
    /// The content that `create()` writes by default.
    pub const DEFAULT_CONTENT: &'static [u8] = b"data";

    /// `create($storage, $content)`: an [`InMemoryStorage`] without a
    /// storage.
    ///
    /// # Errors
    ///
    /// What the storage and the constructor of `UploadedFile` throw.
    pub fn create(
        &self,
        storage: Option<Arc<dyn StorageInterface>>,
        content: &[u8],
    ) -> Result<UploadedFile> {
        let storage = match storage {
            Some(storage) => storage,
            None => Arc::new(InMemoryStorage::new(None)?),
        };
        let extension = match pathinfo_extension(self.original_name.as_bytes()) {
            b"" => String::new(),
            extension => format!(".{}", String::from_utf8_lossy(extension)),
        };
        let path = format!(".tmp/completed/{EXPIRES_AT}-{}{extension}", self.id);
        storage.write(&path, Content::Bytes(content.to_vec()))?;
        UploadedFile::new(UploadedFileArguments {
            id: self.id.clone(),
            uploader: self.uploader.clone(),
            path,
            original_name: self.original_name.as_str().into(),
            mime_type: self.mime_type.as_str().into(),
            size: self.size,
            created_at: DateTimeImmutable::from_timestamp(CREATED_AT, 0, TimeZone::Offset(0)),
            expires_at: DateTimeImmutable::from_timestamp(EXPIRES_AT, 0, TimeZone::Offset(0)),
            owner_id: self.owner_id.clone(),
            tenant_id: self.tenant_id.clone(),
            field_name: self.field_name.clone(),
            access: Some(UploadedFileAccess::new(storage)),
            checksum: None,
            checksum_algorithm: None,
        })
    }
}
