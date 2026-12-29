//! Port of `AssembledUpload`: the file that a storage made of the chunks.
//!
//! Upstream: symfony/ux-upload src/Storage/AssembledUpload.php

/// `AssembledUpload`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssembledUpload {
    /// `$path`, inside the storage.
    pub path: String,
    /// `$size`, in bytes.
    pub size: i64,
    /// `$hash`, when the caller asked for one.
    pub hash: Option<String>,
}
