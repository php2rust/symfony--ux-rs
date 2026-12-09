//! The `Symfony\UX\Icons\Exception` namespace, and the PHP exceptions the
//! package throws, as one error type.
//!
//! Upstream: none

pub mod icon_not_found_exception;

use std::{error, fmt, sync};

pub use icon_not_found_exception::IconNotFoundException;
use psr_cache::Throwable;

/// What a method of the package throws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `\InvalidArgumentException`.
    InvalidArgument(String),
    /// `IconNotFoundException`.
    IconNotFound(IconNotFoundException),
    /// `\RuntimeException`.
    Runtime(String),
    /// Another exception that passes through, such as the HTTP client's.
    Thrown {
        /// The PHP class.
        class: String,
        /// The message.
        message: String,
        /// `$e instanceof \RuntimeException`.
        runtime: bool,
    },
}

impl Error {
    /// The PHP exception class.
    #[must_use]
    pub fn class(&self) -> &str {
        match self {
            Self::InvalidArgument(_) => "InvalidArgumentException",
            Self::IconNotFound(_) => icon_not_found_exception::CLASS,
            Self::Runtime(_) => "RuntimeException",
            Self::Thrown { class, .. } => class,
        }
    }

    /// The PHP exception message.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidArgument(message)
            | Self::Runtime(message)
            | Self::Thrown { message, .. } => message,
            Self::IconNotFound(e) => e.message(),
        }
    }

    /// `$e instanceof \RuntimeException`.
    #[must_use]
    pub const fn is_runtime(&self) -> bool {
        matches!(
            self,
            Self::IconNotFound(_) | Self::Runtime(_) | Self::Thrown { runtime: true, .. }
        )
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

impl From<symfony_http_client::Exception> for Error {
    fn from(e: symfony_http_client::Exception) -> Self {
        Self::Thrown {
            class: e.class(),
            message: e.message().to_string_lossy().into_owned(),
            runtime: e.is_a("RuntimeException"),
        }
    }
}

/// An error of the package, through a cache's callback.
#[expect(
    clippy::disallowed_types,
    reason = "psr-cache's Throwable is an Arc, as PHP shares a thrown exception"
)]
pub(crate) fn to_throwable(error: Error) -> Throwable {
    sync::Arc::new(error)
}

/// The error a cache gives back: the package's own error, or the
/// cache's.
pub(crate) fn from_throwable(throwable: &Throwable) -> Error {
    throwable
        .downcast_ref::<Error>()
        .cloned()
        .unwrap_or_else(|| Error::Runtime(throwable.to_string()))
}
