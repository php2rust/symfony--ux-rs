//! Port of `Symfony\UX\Icons\Exception\IconNotFoundException`.
//!
//! Upstream: symfony/ux-icons src/Exception/IconNotFoundException.php

use std::{error, fmt};

use crate::exception::Error;

/// The PHP class name.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Exception\\IconNotFoundException";

/// `IconNotFoundException`, a `\RuntimeException`: its message and the
/// previous exception.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconNotFoundException {
    message: String,
    previous: Option<Box<Error>>,
}

impl IconNotFoundException {
    /// `new IconNotFoundException($message)`.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            previous: None,
        }
    }

    /// `new IconNotFoundException($message, previous: $previous)`.
    pub fn with_previous(message: impl Into<String>, previous: Option<Error>) -> Self {
        Self {
            message: message.into(),
            previous: previous.map(Box::new),
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getPrevious()`.
    #[must_use]
    pub fn previous(&self) -> Option<&Error> {
        self.previous.as_deref()
    }
}

impl fmt::Display for IconNotFoundException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl error::Error for IconNotFoundException {}
