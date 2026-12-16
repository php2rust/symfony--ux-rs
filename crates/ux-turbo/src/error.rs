//! What the ported PHP code throws: the class and the message of the
//! exception or error, with the parents `instanceof` checks.
//!
//! Upstream: none

use std::error::Error as StdError;
use std::fmt;
use std::result::Result as StdResult;

/// `\InvalidArgumentException`.
pub const INVALID_ARGUMENT_EXCEPTION: &str = "InvalidArgumentException";
/// `\LogicException`.
pub const LOGIC_EXCEPTION: &str = "LogicException";
/// `\TypeError`.
pub const TYPE_ERROR: &str = "TypeError";

/// The parents (classes and interfaces) of the classes thrown here.
const PARENTS: &[(&str, &[&str])] = &[
    (
        INVALID_ARGUMENT_EXCEPTION,
        &["LogicException", "Exception", "Throwable"],
    ),
    (LOGIC_EXCEPTION, &["Exception", "Throwable"]),
    (TYPE_ERROR, &["Error", "Throwable"]),
];

/// A thrown exception or error: its class and message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: String,
    message: String,
}

/// A result of the ported code.
pub type Result<T, E = Error> = StdResult<T, E>;

impl Error {
    /// `new $class($message)`.
    pub fn new(class: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            class: class.into(),
            message: message.into(),
        }
    }

    /// `new \InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(INVALID_ARGUMENT_EXCEPTION, message)
    }

    /// `new \LogicException($message)`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(LOGIC_EXCEPTION, message)
    }

    /// The class thrown (`$e::class`).
    #[must_use]
    pub fn class(&self) -> &str {
        &self.class
    }

    /// `$e->getMessage()`.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `$e instanceof $class`.
    #[must_use]
    pub fn is_instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.eq_ignore_ascii_case(class)
            || PARENTS
                .iter()
                .find(|(c, _)| c.eq_ignore_ascii_case(&self.class))
                .is_some_and(|(_, parents)| parents.iter().any(|p| p.eq_ignore_ascii_case(class)))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class, self.message)
    }
}

impl StdError for Error {}
