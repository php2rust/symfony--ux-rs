//! The bundle's exceptions: `InvalidArgumentException` and its
//! `IncompleteDsnException` and `UnsupportedSchemeException` subclasses,
//! and `LogicException`. All implement `ExceptionInterface`.
//!
//! Upstream: symfony/ux-image src/Exception/ExceptionInterface.php
//! src/Exception/IncompleteDsnException.php
//! src/Exception/InvalidArgumentException.php
//! src/Exception/LogicException.php
//! src/Exception/UnsupportedSchemeException.php

#![expect(
    clippy::disallowed_types,
    reason = "providers, factories and renderers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;
use std::{error, fmt};

use php_value::Thrown;

use crate::provider::bridges;
use crate::provider::dsn::Dsn;

/// The PHP class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// `Symfony\UX\Image\Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Symfony\UX\Image\Exception\IncompleteDsnException`.
    IncompleteDsn,
    /// `Symfony\UX\Image\Exception\UnsupportedSchemeException`.
    UnsupportedScheme,
    /// `Symfony\UX\Image\Exception\LogicException`.
    Logic,
    /// PHP's `\TypeError`, from a call with an argument of the wrong type
    /// (coercive mode).
    Type,
}

impl ErrorClass {
    /// The class name, as `$e::class` gives it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::InvalidArgument => "Symfony\\UX\\Image\\Exception\\InvalidArgumentException",
            Self::IncompleteDsn => "Symfony\\UX\\Image\\Exception\\IncompleteDsnException",
            Self::UnsupportedScheme => "Symfony\\UX\\Image\\Exception\\UnsupportedSchemeException",
            Self::Logic => "Symfony\\UX\\Image\\Exception\\LogicException",
            Self::Type => "TypeError",
        }
    }

    /// `$e instanceof $class` for an exception of this class.
    pub fn is_a(self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if self == Self::Type {
            return ["TypeError", "Error", "Throwable"]
                .iter()
                .any(|name| name.eq_ignore_ascii_case(class));
        }
        let parents: &[&str] = match self {
            Self::Logic => &["LogicException"],
            Self::InvalidArgument => &["InvalidArgumentException", "LogicException"],
            Self::Type => &[],
            Self::IncompleteDsn | Self::UnsupportedScheme => &[
                Self::InvalidArgument.name(),
                "InvalidArgumentException",
                "LogicException",
            ],
        };
        [
            self.name(),
            "Symfony\\UX\\Image\\Exception\\ExceptionInterface",
            "Exception",
            "Throwable",
        ]
        .iter()
        .chain(parents)
        .any(|name| name.eq_ignore_ascii_case(class))
    }
}

/// The exception before this one (`getPrevious()`).
pub type Previous = Arc<dyn error::Error + Send + Sync>;

/// An exception of the bundle: its class, message and previous exception.
#[derive(Debug, Clone)]
pub struct Error {
    class: ErrorClass,
    message: String,
    previous: Option<Previous>,
}

impl Error {
    /// `new`: the constructor.
    pub fn new(class: ErrorClass, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            previous: None,
        }
    }

    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(ErrorClass::InvalidArgument, message)
    }

    /// `new LogicException($message)`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(ErrorClass::Logic, message)
    }

    /// `new UnsupportedSchemeException($dsn, $previous)`.
    pub fn unsupported_scheme(dsn: &Dsn, previous: Option<Previous>) -> Self {
        let provider = dsn.scheme();
        let message = match bridges::get(provider) {
            Some(bridge) if !bridges::is_installed(&bridge) => format!(
                "Unable to generate images via \"{provider}\" as the bridge is not installed. Try running \"composer require symfony/ux-{provider}-image\"."
            ),
            _ => format!("The image provider \"{provider}\" is not supported."),
        };
        Self {
            class: ErrorClass::UnsupportedScheme,
            message,
            previous,
        }
    }

    /// The same exception with `previous` as its previous exception.
    #[must_use]
    pub fn with_previous(mut self, previous: Previous) -> Self {
        self.previous = Some(previous);
        self
    }

    /// `class()`.
    pub const fn class(&self) -> ErrorClass {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getPrevious()`.
    pub const fn previous(&self) -> Option<&Previous> {
        self.previous.as_ref()
    }

    /// `instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        self.class.is_a(class)
    }

    /// The exception as PHP code (a Twig template) sees it.
    pub fn to_thrown(&self) -> Thrown {
        Thrown::new(self.class.name(), self.message.as_str(), 0)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|previous| previous as &(dyn error::Error + 'static))
    }
}
