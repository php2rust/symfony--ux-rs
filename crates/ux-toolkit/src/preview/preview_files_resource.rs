//! `PreviewFilesResource`: keeps the container fresh only while every
//! generated preview file exists, so a deleted file gets generated again.
//!
//! Upstream: symfony/ux-toolkit src/Preview/PreviewFilesResource.php

use std::fs;

use php_value::{Key, PhpArray, Value};
use symfony_config::Error;
use symfony_config::resource::{ResourceInterface, SelfCheckingResourceInterface};

/// The class name.
const CLASS: &str = "Symfony\\UX\\Toolkit\\Preview\\PreviewFilesResource";

/// `final class PreviewFilesResource implements SelfCheckingResourceInterface`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFilesResource {
    files: Vec<String>,
}

impl PreviewFilesResource {
    /// `new PreviewFilesResource($files)`.
    pub const fn new(files: Vec<String>) -> Self {
        Self { files }
    }
}

impl ResourceInterface for PreviewFilesResource {
    fn class(&self) -> &str {
        CLASS
    }

    fn to_string(&self) -> Vec<u8> {
        format!("ux_toolkit.preview_files.{}", self.files.join(",")).into_bytes()
    }

    fn serialize(&self) -> Result<PhpArray, Error> {
        let mut files = PhpArray::new();
        for (i, file) in (0_i64..).zip(&self.files) {
            files.insert(Key::Int(i), Value::from(file.as_str()));
        }
        let mut data = PhpArray::new();
        data.insert(Key::from(format!("\0{CLASS}\0files")), Value::Array(files));
        Ok(data)
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for PreviewFilesResource {
    fn is_fresh(&self, _timestamp: i64) -> Result<bool, Error> {
        Ok(self
            .files
            .iter()
            .all(|file| fs::metadata(file).is_ok_and(|m| m.is_file())))
    }
}
