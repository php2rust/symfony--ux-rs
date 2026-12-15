//! The exceptions the Toolkit throws: PHP's own `\InvalidArgumentException`,
//! `\RuntimeException` and `\LogicException`.
//!
//! Upstream: none

use std::result::Result as StdResult;
use std::{error, fmt};

/// The PHP class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// `\InvalidArgumentException`.
    InvalidArgument,
    /// `\RuntimeException`.
    Runtime,
    /// `\LogicException`.
    Logic,
}

impl ErrorClass {
    /// The class name, as `$e::class` gives it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::InvalidArgument => "InvalidArgumentException",
            Self::Runtime => "RuntimeException",
            Self::Logic => "LogicException",
        }
    }

    /// `$e instanceof $class` for an exception of this class.
    pub fn is_a(self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let parents: &[&str] = match self {
            Self::InvalidArgument => &["InvalidArgumentException", "LogicException"],
            Self::Runtime => &["RuntimeException"],
            Self::Logic => &["LogicException"],
        };
        parents
            .iter()
            .chain(&["Exception", "Throwable"])
            .any(|name| name.eq_ignore_ascii_case(class))
    }
}

/// An exception of the Toolkit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: ErrorClass,
    message: String,
}

impl Error {
    /// `new $class($message)`.
    pub fn new(class: ErrorClass, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
        }
    }

    /// `new \InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(ErrorClass::InvalidArgument, message)
    }

    /// `new \RuntimeException($message)`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(ErrorClass::Runtime, message)
    }

    /// `new \LogicException($message)`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(ErrorClass::Logic, message)
    }

    /// The exception's class.
    pub const fn class(&self) -> ErrorClass {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        self.class.is_a(class)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl error::Error for Error {}

/// A result with an [`Error`].
pub type Result<T> = StdResult<T, Error>;
