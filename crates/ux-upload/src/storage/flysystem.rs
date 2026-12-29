//! The part of league/flysystem's `FilesystemOperator` that
//! [`super::FlysystemStorage`] calls. An application implements it for its
//! object storage.
//!
//! Upstream: none

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

use php_value::stream::Resource;

use crate::exception::{Error, Throwable};

/// `League\Flysystem\FilesystemOperator`.
pub const FILESYSTEM_OPERATOR: &str = "League\\Flysystem\\FilesystemOperator";

/// What a filesystem throws.
#[derive(Debug, Clone)]
pub enum FilesystemError {
    /// An exception that implements `League\Flysystem\FilesystemException`.
    Filesystem(FilesystemException),
    /// Any other exception.
    Other(Throwable),
}

/// `League\Flysystem\FilesystemException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesystemException {
    /// The PHP class, such as `League\Flysystem\UnableToReadFile`.
    pub class: String,
    /// `getMessage()`.
    pub message: String,
}

impl FilesystemError {
    /// An exception of league/flysystem, by its short class name.
    #[must_use]
    pub fn new(class: &str, message: impl Into<String>) -> Self {
        Self::Filesystem(FilesystemException {
            class: format!("League\\Flysystem\\{class}"),
            message: message.into(),
        })
    }
}

impl fmt::Display for FilesystemException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl StdError for FilesystemException {}

impl From<FilesystemError> for Error {
    fn from(error: FilesystemError) -> Self {
        match error {
            FilesystemError::Filesystem(exception) => Self::Other(Arc::new(exception)),
            FilesystemError::Other(error) => Self::from_shared(error),
        }
    }
}

/// `League\Flysystem\StorageAttributes`: an entry of a listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageAttributes {
    /// A file, with its path.
    File(String),
    /// A directory, with its path.
    Directory(String),
}

impl StorageAttributes {
    /// `path()`.
    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::File(path) | Self::Directory(path) => path,
        }
    }

    /// `isFile()`.
    #[must_use]
    pub const fn is_file(&self) -> bool {
        matches!(self, Self::File(_))
    }

    /// `isDir()`.
    #[must_use]
    pub const fn is_dir(&self) -> bool {
        matches!(self, Self::Directory(_))
    }

    /// `basename($this->path())`.
    pub(crate) fn name(&self) -> &str {
        self.path().rsplit('/').next().unwrap_or_default()
    }
}

/// What the operations give.
pub type FilesystemResult<T> = Result<T, FilesystemError>;

/// `FilesystemOperator`: files at relative paths with `/`.
#[expect(
    clippy::missing_errors_doc,
    reason = "each method gives the exceptions of the filesystem"
)]
pub trait FilesystemOperator: Send + Sync {
    /// `fileExists($location)`.
    fn file_exists(&self, location: &str) -> FilesystemResult<bool>;

    /// `directoryExists($location)`.
    fn directory_exists(&self, location: &str) -> FilesystemResult<bool>;

    /// `read($location)`.
    fn read(&self, location: &str) -> FilesystemResult<Vec<u8>>;

    /// `readStream($location)`.
    fn read_stream(&self, location: &str) -> FilesystemResult<Resource>;

    /// `write($location, $contents)`.
    fn write(&self, location: &str, contents: &[u8]) -> FilesystemResult<()>;

    /// `writeStream($location, $contents)`.
    fn write_stream(&self, location: &str, contents: &Resource) -> FilesystemResult<()>;

    /// `delete($location)`: no error for a file that is not there.
    fn delete(&self, location: &str) -> FilesystemResult<()>;

    /// `deleteDirectory($location)`: no error for a directory that is not
    /// there.
    fn delete_directory(&self, location: &str) -> FilesystemResult<()>;

    /// `listContents($location, $deep)`.
    fn list_contents(&self, location: &str, deep: bool)
    -> FilesystemResult<Vec<StorageAttributes>>;
}
