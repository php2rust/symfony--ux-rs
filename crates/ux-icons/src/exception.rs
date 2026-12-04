//! The `Symfony\UX\Icons\Exception` namespace, and the PHP exceptions the
//! package throws, as one error type.
//!
//! Upstream: none

pub mod icon_not_found_exception;

use std::{error, fmt};

pub use icon_not_found_exception::IconNotFoundException;

/// What a method of the package throws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `\InvalidArgumentException`.
    InvalidArgument(String),
    /// `IconNotFoundException`.
    IconNotFound(IconNotFoundException),
    /// `\RuntimeException`.
    Runtime(String),
}

impl Error {
    /// The PHP exception class.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::InvalidArgument(_) => "InvalidArgumentException",
            Self::IconNotFound(_) => icon_not_found_exception::CLASS,
            Self::Runtime(_) => "RuntimeException",
        }
    }

    /// The PHP exception message.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidArgument(message) | Self::Runtime(message) => message,
            Self::IconNotFound(e) => e.message(),
        }
    }

    /// `$e instanceof \RuntimeException`.
    #[must_use]
    pub const fn is_runtime(&self) -> bool {
        matches!(self, Self::IconNotFound(_) | Self::Runtime(_))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl error::Error for Error {}

impl From<IconNotFoundException> for Error {
    fn from(e: IconNotFoundException) -> Self {
        Self::IconNotFound(e)
    }
}
