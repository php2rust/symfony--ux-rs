//! The `Symfony\UX\Css\Exception` namespace: its exceptions, as one error
//! type.
//!
//! Upstream: symfony/ux-css src/Exception/ExceptionInterface.php src/Exception/InvalidArgumentException.php src/Exception/InvalidStyleException.php src/Exception/UnsupportedStyleException.php

use std::{error, fmt};

const INVALID_CONFIGURATION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

/// symfony/filesystem's `IOException`.
pub(crate) const IO_EXCEPTION: &str = "Symfony\\Component\\Filesystem\\Exception\\IOException";

/// What the package throws: a class that implements `ExceptionInterface`,
/// or a PHP error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `InvalidArgumentException`.
    InvalidArgument(String),
    /// `InvalidStyleException`: a style hash that `css()` refuses, for an
    /// unknown property or condition, or for a value that the strictness
    /// options do not allow.
    InvalidStyle(String),
    /// `UnsupportedStyleException`.
    UnsupportedStyle(String),
    /// Another exception that passes through.
    Thrown {
        /// The PHP class.
        class: String,
        /// The message.
        message: String,
    },
}

impl Error {
    /// The PHP class.
    #[must_use]
    pub fn class(&self) -> &str {
        match self {
            Self::InvalidArgument(_) => "Symfony\\UX\\Css\\Exception\\InvalidArgumentException",
            Self::InvalidStyle(_) => "Symfony\\UX\\Css\\Exception\\InvalidStyleException",
            Self::UnsupportedStyle(_) => "Symfony\\UX\\Css\\Exception\\UnsupportedStyleException",
            Self::Thrown { class, .. } => class,
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidArgument(message)
            | Self::InvalidStyle(message)
            | Self::UnsupportedStyle(message)
            | Self::Thrown { message, .. } => message,
        }
    }

    /// `$e instanceof ExceptionInterface`.
    #[must_use]
    pub const fn is_package_exception(&self) -> bool {
        !matches!(self, Self::Thrown { .. })
    }

    /// The `\TypeError` PHP throws for a value of another type.
    pub(crate) fn type_error(message: impl Into<String>) -> Self {
        Self::Thrown {
            class: "TypeError".to_owned(),
            message: message.into(),
        }
    }

    /// symfony/config's `InvalidConfigurationException`.
    pub(crate) fn invalid_configuration(message: impl Into<String>) -> Self {
        Self::Thrown {
            class: INVALID_CONFIGURATION.to_owned(),
            message: message.into(),
        }
    }

    /// PHP's `\RuntimeException`.
    pub(crate) fn runtime(message: impl Into<String>) -> Self {
        Self::Thrown {
            class: "RuntimeException".to_owned(),
            message: message.into(),
        }
    }

    /// PHP's `\JsonException`.
    pub(crate) fn json(message: impl Into<String>) -> Self {
        Self::Thrown {
            class: "JsonException".to_owned(),
            message: message.into(),
        }
    }
}

/// The exception as Twig sees it.
#[must_use]
pub fn to_twig(error: &Error) -> twig::Error {
    twig::Error::exception(error.class(), error.message())
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl error::Error for Error {}
