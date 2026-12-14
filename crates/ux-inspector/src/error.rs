//! What the ported PHP code throws: the class and the message of the
//! exception or error.
//!
//! Upstream: none

use std::error::Error as StdError;
use std::fmt;

use php_value::Thrown;
use symfony_http_foundation::exception::Error as HttpFoundationError;
use symfony_routing::exception::Error as RoutingError;

/// A PHP exception or error: `$e::class` and `$e->getMessage()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The class name, without a leading backslash.
    pub class: String,
    /// The message.
    pub message: String,
    /// `$e->getPrevious()`.
    pub previous: Option<Box<Self>>,
}

impl Error {
    /// `new $class($message)`.
    #[must_use]
    pub fn new(class: &str, message: String) -> Self {
        Self {
            class: class.to_owned(),
            message,
            previous: None,
        }
    }

    /// `new $class($message, previous: $previous)`.
    #[must_use]
    pub fn with_previous(class: &str, message: String, previous: Self) -> Self {
        Self {
            previous: Some(Box::new(previous)),
            ..Self::new(class, message)
        }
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

impl From<RoutingError> for Error {
    fn from(error: RoutingError) -> Self {
        Self::new(
            error.class().name(),
            error.message().to_string_lossy().into_owned(),
        )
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

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::new(&thrown.class, thrown.message.to_string_lossy().into_owned())
    }
}
