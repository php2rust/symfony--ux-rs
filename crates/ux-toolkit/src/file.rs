//! `File`: a file of a recipe, and where it is installed.
//!
//! Upstream: symfony/ux-toolkit src/File.php

use std::fmt;

use symfony_filesystem::path::Path;

use crate::assert::Assert;
use crate::exception::{Error, Result};

/// `final class File`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// `$sourceRelativePathName`.
    pub source_relative_path_name: String,
    /// `$destinationRelativePathName`.
    pub destination_relative_path_name: String,
}

impl File {
    /// `new File($sourceRelativePathName, $destinationRelativePathName)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for an absolute path or a path with
    /// a ".." segment.
    pub fn new(source: impl Into<String>, destination: impl Into<String>) -> Result<Self> {
        let source = source.into();
        let destination = destination.into();
        if !Path::is_relative(source.as_bytes()) {
            return Err(Error::invalid_argument(format!(
                "The source path \"{source}\" must be relative."
            )));
        }
        if !Path::is_relative(destination.as_bytes()) {
            return Err(Error::invalid_argument(format!(
                "The destination path \"{destination}\" must be relative."
            )));
        }
        Assert::path_does_not_escape_directory(&source)?;
        Assert::path_does_not_escape_directory(&destination)?;
        Ok(Self {
            source_relative_path_name: source,
            destination_relative_path_name: destination,
        })
    }
}

impl fmt::Display for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.source_relative_path_name)
    }
}
