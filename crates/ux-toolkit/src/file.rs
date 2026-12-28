//! `File`: a file of a recipe, and where it is installed.
//!
//! Upstream: symfony/ux-toolkit src/File.php

use std::fmt;

use symfony_filesystem::path::Path;
use symfony_finder::Finder;

use crate::assert::Assert;
use crate::exception::{Error, Result};
use crate::recipe::recipe::join;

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
    /// An `\InvalidArgumentException` for an absolute path, a path with a
    /// ".." segment or a control character, or a destination reserved by
    /// Git.
    pub fn new(source: impl Into<String>, destination: impl Into<String>) -> Result<Self> {
        let source = source.into();
        let destination = destination.into();
        Assert::path_has_no_control_characters(&source)?;
        Assert::path_has_no_control_characters(&destination)?;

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
        Assert::path_is_not_reserved_by_git(&destination)?;
        Ok(Self {
            source_relative_path_name: source,
            destination_relative_path_name: destination,
        })
    }

    /// `File::collect($absolutePath, $copyFiles)`: the files to copy for
    /// the `copy-files` entries of a kit or recipe manifest, whose sources
    /// are relative to `absolute_path`.
    ///
    /// # Errors
    ///
    /// The finder's exception for a missing copy-files directory, or the
    /// errors of [`Self::new`].
    pub fn collect(absolute_path: &str, copy_files: &[(String, String)]) -> Result<Vec<Self>> {
        let mut files = Vec::new();
        for (source, destination) in copy_files {
            let directory = join(&[absolute_path, source])?;
            let mut finder = Finder::new();
            finder
                .r#in(directory.as_str())
                .map_err(|e| Error::finder(&e))?
                .sort_by_name(false)
                .files();
            for file in finder.get_iterator().map_err(|e| Error::finder(&e))? {
                let file = file.map_err(|e| Error::finder(&e))?;
                let relative = String::from_utf8_lossy(file.get_relative_pathname()).into_owned();
                files.push(Self::new(
                    join(&[source, &relative])?,
                    join(&[destination, &relative])?,
                )?);
            }
        }
        Ok(files)
    }
}

impl fmt::Display for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.source_relative_path_name)
    }
}
