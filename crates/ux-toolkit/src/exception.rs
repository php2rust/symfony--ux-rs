//! The exceptions the Toolkit throws: PHP's own `\InvalidArgumentException`,
//! `\RuntimeException` and `\LogicException`.
//!
//! Upstream: none

use std::result::Result as StdResult;
use std::{error, fmt};

use league_commonmark::exception::Error as CommonMarkError;
use php_value::json::JsonError;

/// The PHP class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// `\InvalidArgumentException`.
    InvalidArgument,
    /// `\RuntimeException`.
    Runtime,
    /// `\LogicException`.
    Logic,
    /// `\JsonException`.
    Json,
    /// `Symfony\Component\Finder\Exception\DirectoryNotFoundException`.
    DirectoryNotFound,
    /// `\TypeError`: a value of the wrong type for a typed parameter.
    Type,
    /// The exception of a library (league/commonmark, Twig), by its
    /// class name.
    Other(&'static str),
}

impl ErrorClass {
    /// The class name, as `$e::class` gives it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::InvalidArgument => "InvalidArgumentException",
            Self::Runtime => "RuntimeException",
            Self::Logic => "LogicException",
            Self::Json => "JsonException",
            Self::DirectoryNotFound => {
                "Symfony\\Component\\Finder\\Exception\\DirectoryNotFoundException"
            }
            Self::Type => "TypeError",
            Self::Other(class) => class,
        }
    }

    /// `$e instanceof $class` for an exception of this class.
    pub fn is_a(self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let other;
        let parents: &[&str] = match self {
            Self::InvalidArgument => &["InvalidArgumentException", "LogicException"],
            Self::Runtime => &["RuntimeException"],
            Self::Logic => &["LogicException"],
            Self::Json => &["JsonException"],
            Self::DirectoryNotFound => &[
                "Symfony\\Component\\Finder\\Exception\\DirectoryNotFoundException",
                "Symfony\\Component\\Finder\\Exception\\ExceptionInterface",
                "InvalidArgumentException",
                "LogicException",
            ],
            Self::Type => &["TypeError", "Error"],
            Self::Other(class) => {
                other = [class];
                &other
            }
        };
        let base: &[&str] = if matches!(self, Self::Type) {
            &["Throwable"]
        } else {
            &["Exception", "Throwable"]
        };
        parents
            .iter()
            .chain(base)
            .any(|name| name.eq_ignore_ascii_case(class))
    }
}

/// An exception of the Toolkit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: ErrorClass,
    message: String,
    previous: Option<Box<Self>>,
}

impl Error {
    /// `new $class($message)`.
    pub fn new(class: ErrorClass, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            previous: None,
        }
    }

    /// The same error, with `$previous` set.
    #[must_use]
    pub fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Self> {
        self.previous.as_deref()
    }

    /// The `\JsonException` that `json_decode(..., JSON_THROW_ON_ERROR)`
    /// throws.
    pub fn json(error: JsonError) -> Self {
        Self::new(ErrorClass::Json, error.message())
    }

    /// An exception of symfony/filesystem (an `IOException` is a
    /// `\RuntimeException`), as the Toolkit lets it through.
    pub fn filesystem(error: &symfony_filesystem::Error) -> Self {
        let class = match error.class() {
            symfony_filesystem::Class::InvalidArgument => ErrorClass::InvalidArgument,
            _ => ErrorClass::Runtime,
        };
        Self::new(class, String::from_utf8_lossy(error.message()))
    }

    /// An exception of symfony/finder, as the Toolkit lets it through.
    pub fn finder(error: &symfony_finder::Error) -> Self {
        let class = match error {
            symfony_finder::Error::DirectoryNotFound(_) => ErrorClass::DirectoryNotFound,
            symfony_finder::Error::InvalidArgument(_) => ErrorClass::InvalidArgument,
            symfony_finder::Error::Logic(_) => ErrorClass::Logic,
            _ => ErrorClass::Runtime,
        };
        Self::new(class, error.message())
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

impl From<CommonMarkError> for Error {
    fn from(error: CommonMarkError) -> Self {
        Self::new(ErrorClass::Other(error.class()), error.message())
    }
}
