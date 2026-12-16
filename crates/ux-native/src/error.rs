//! What the ported PHP code throws: the class and the message of the
//! exception or error.
//!
//! Upstream: none

use std::error::Error as StdError;
use std::fmt;

use php_value::Thrown;
use symfony_filesystem::Error as FilesystemError;
use symfony_http_foundation::exception::Error as HttpFoundationError;

/// A PHP exception or error: `$e::class` and `$e->getMessage()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The class name, without a leading backslash.
    pub class: String,
    /// The message.
    pub message: String,
}

impl Error {
    /// `new $class($message)`.
    #[must_use]
    pub fn new(class: &str, message: impl Into<String>) -> Self {
        Self {
            class: class.to_owned(),
            message: message.into(),
        }
    }

    /// `new \InvalidArgumentException($message)`.
    #[must_use]
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new("InvalidArgumentException", message)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class, self.message)
    }
}

impl StdError for Error {}

impl From<Error> for Thrown {
    fn from(error: Error) -> Self {
        Self::new(error.class, error.message, 0)
    }
}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::new(&thrown.class, thrown.message.to_string_lossy().into_owned())
    }
}

impl From<HttpFoundationError> for Error {
    fn from(error: HttpFoundationError) -> Self {
        Self::new(
            error.class().name(),
            error.message().to_string_lossy().into_owned(),
        )
    }
}

impl From<FilesystemError> for Error {
    fn from(error: FilesystemError) -> Self {
        Self::new(
            error.class().name(),
            String::from_utf8_lossy(error.message()).into_owned(),
        )
    }
}
