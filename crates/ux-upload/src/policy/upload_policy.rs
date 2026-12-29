//! Port of `UploadPolicy`: the limits that a form field sets.
//!
//! Upstream: symfony/ux-upload src/Policy/UploadPolicy.php

use php_value::PhpString;

use crate::exception::{Error, Result};

/// `UploadPolicy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadPolicy {
    /// `$uploader`: the name of the uploader.
    pub uploader: String,
    /// `$maxSize`, in bytes; 0 is no limit.
    pub max_size: i64,
    /// `$allowedTypes`: MIME types, also `image/*`; an empty list allows
    /// all types.
    pub allowed_types: Vec<String>,
    /// `$maxFiles`.
    pub max_files: i64,
    /// `$expiresAt`: a Unix timestamp.
    pub expires_at: i64,
    /// `$fieldName`.
    pub field_name: Option<String>,
}

impl UploadPolicy {
    /// `allows($mimeType)`.
    #[must_use]
    pub fn allows(&self, mime_type: &[u8]) -> bool {
        self.allowed_types.is_empty() || matches_type(&self.allowed_types, mime_type)
    }

    /// What the controller and the form type do with the policy before an
    /// upload.
    pub(crate) fn check(&self, file_size: i64, mime_type: &PhpString) -> Result<()> {
        if self.max_size > 0 && file_size > self.max_size {
            return Err(Error::Validation(format!(
                "File size exceeds form policy limit of {} bytes.",
                self.max_size
            )));
        }
        if !self.allows(mime_type.as_bytes()) {
            return Err(Error::Validation(format!(
                "MIME type \"{}\" is not allowed by the form policy.",
                mime_type.to_string_lossy()
            )));
        }
        Ok(())
    }

    /// `getUploaderName()`.
    #[must_use]
    pub fn get_uploader_name(&self) -> &str {
        &self.uploader
    }

    /// `getMaxSize()`.
    #[must_use]
    pub const fn get_max_size(&self) -> i64 {
        self.max_size
    }

    /// `getAllowedTypes()`.
    #[must_use]
    pub fn get_allowed_types(&self) -> &[String] {
        &self.allowed_types
    }

    /// `getMaxFiles()`.
    #[must_use]
    pub const fn get_max_files(&self) -> i64 {
        self.max_files
    }

    /// `getExpiresAt()`.
    #[must_use]
    pub const fn get_expires_at(&self) -> i64 {
        self.expires_at
    }

    /// `getFieldName()`.
    #[must_use]
    pub fn get_field_name(&self) -> Option<&str> {
        self.field_name.as_deref()
    }
}

/// Whether one of `allowed` is `mime_type`, or its group as `image/*`.
pub(crate) fn matches_type(allowed: &[String], mime_type: &[u8]) -> bool {
    allowed.iter().any(|allowed| {
        allowed.as_bytes() == mime_type
            || (allowed.ends_with("/*")
                && mime_type.starts_with(&allowed.as_bytes()[..allowed.len() - 1]))
    })
}
