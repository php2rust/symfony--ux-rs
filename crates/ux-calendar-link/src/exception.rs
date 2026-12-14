//! Port of src/Exception: `InvalidArgumentException` and
//! `UnknownProviderException`, with the errors of the components the
//! package calls (symfony/uid's, the date extension's).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Exception/ExceptionInterface.php src/Exception/InvalidArgumentException.php src/Exception/UnknownProviderException.php

use std::error::Error as StdError;
use std::fmt;
use std::result::Result as StdResult;

use php_date::DateError;

/// `InvalidArgumentException::class`.
pub const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\UX\\CalendarLink\\Exception\\InvalidArgumentException";

/// `UnknownProviderException::class`.
pub const UNKNOWN_PROVIDER_EXCEPTION: &str =
    "Symfony\\UX\\CalendarLink\\Exception\\UnknownProviderException";

/// What the package throws.
#[derive(Debug, Clone)]
pub enum Error {
    /// `InvalidArgumentException`.
    InvalidArgument(String),
    /// `UnknownProviderException` (an `InvalidArgumentException`).
    UnknownProvider(String),
    /// An exception of symfony/uid (`UuidFactory`, `MockUuidFactory`).
    Uid(symfony_uid::Error),
    /// An exception of the date classes.
    Date(DateError),
    /// An exception of the container while it makes a service.
    Service(String),
}

impl Error {
    /// The exception's class.
    #[must_use]
    pub fn class(&self) -> &str {
        match self {
            Self::InvalidArgument(_) => INVALID_ARGUMENT_EXCEPTION,
            Self::UnknownProvider(_) => UNKNOWN_PROVIDER_EXCEPTION,
            Self::Uid(e) => {
                if e.is_a("InvalidArgumentException") {
                    "Symfony\\Component\\Uid\\Exception\\InvalidArgumentException"
                } else {
                    "Symfony\\Component\\Uid\\Exception\\LogicException"
                }
            }
            Self::Date(e) => e.class(),
            Self::Service(_) => {
                "Symfony\\Component\\DependencyInjection\\Exception\\RuntimeException"
            }
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidArgument(m) | Self::UnknownProvider(m) | Self::Service(m) => m,
            Self::Uid(e) => e.message(),
            Self::Date(e) => e.message(),
        }
    }

    /// `$e instanceof InvalidArgumentException` (this package's).
    #[must_use]
    pub const fn is_invalid_argument(&self) -> bool {
        matches!(self, Self::InvalidArgument(_) | Self::UnknownProvider(_))
    }

    /// `new UnknownProviderException($name, $available)`.
    #[must_use]
    pub fn unknown_provider(name: &str, available: &[String]) -> Self {
        let available = if available.is_empty() {
            "(none registered)".to_owned()
        } else {
            format!("\"{}\"", available.join("\", \""))
        };
        Self::UnknownProvider(format!(
            "Unknown calendar link provider \"{name}\". Available providers: {available}."
        ))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl StdError for Error {}

impl From<symfony_uid::Error> for Error {
    fn from(e: symfony_uid::Error) -> Self {
        Self::Uid(e)
    }
}

impl From<DateError> for Error {
    fn from(e: DateError) -> Self {
        Self::Date(e)
    }
}

/// A result of the package.
pub type Result<T> = StdResult<T, Error>;
