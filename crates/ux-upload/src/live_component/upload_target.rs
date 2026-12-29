//! Port of `UploadTarget`: the attribute of a live prop that takes
//! completed uploads.
//!
//! Upstream: symfony/ux-upload src/LiveComponent/Attribute/UploadTarget.php

use crate::exception::{Error, Result};

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\LiveComponent\\Attribute\\UploadTarget";

/// `UploadTarget`: a property that `applyUpload()` can write. The client
/// names the property, so a property without the attribute is refused.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadTarget {
    uploader: Option<String>,
    field: Option<String>,
}

impl UploadTarget {
    /// `new UploadTarget($uploader, $field)`: only the uploads of this
    /// uploader and of this form field, such as `profile_photo.photo`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an empty name.
    pub fn new(uploader: Option<&str>, field: Option<&str>) -> Result<Self> {
        for (name, value) in [("uploader", uploader), ("field", field)] {
            if value == Some("") {
                return Err(Error::php_invalid_argument(&format!(
                    "The upload target {name} cannot be empty."
                )));
            }
        }
        Ok(Self {
            uploader: uploader.map(ToOwned::to_owned),
            field: field.map(ToOwned::to_owned),
        })
    }

    /// `$uploader`.
    #[must_use]
    pub fn uploader(&self) -> Option<&str> {
        self.uploader.as_deref()
    }

    /// `$field`.
    #[must_use]
    pub fn field(&self) -> Option<&str> {
        self.field.as_deref()
    }
}
