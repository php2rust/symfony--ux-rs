//! What the ported PHP code throws: the class and the message of the
//! exception or error, with the parents `instanceof` checks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Exception/Exception.php src/Exception/IncompleteDsnException.php src/Exception/InvalidArgumentException.php src/Exception/LogicException.php src/Exception/RuntimeException.php

use std::error::Error as StdError;
use std::fmt;

use php_value::Thrown;

/// `Symfony\UX\Map\Exception\InvalidArgumentException`.
pub const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\UX\\Map\\Exception\\InvalidArgumentException";
/// `Symfony\UX\Map\Exception\IncompleteDsnException`.
pub const INCOMPLETE_DSN_EXCEPTION: &str = "Symfony\\UX\\Map\\Exception\\IncompleteDsnException";
/// `Symfony\UX\Map\Exception\UnsupportedSchemeException`.
pub const UNSUPPORTED_SCHEME_EXCEPTION: &str =
    "Symfony\\UX\\Map\\Exception\\UnsupportedSchemeException";
/// `Symfony\UX\Map\Exception\LogicException`.
pub const LOGIC_EXCEPTION: &str = "Symfony\\UX\\Map\\Exception\\LogicException";
/// `Symfony\UX\Map\Exception\RuntimeException`.
pub const RUNTIME_EXCEPTION: &str = "Symfony\\UX\\Map\\Exception\\RuntimeException";
/// `Symfony\UX\Map\Exception\UnableToDenormalizeOptionsException`.
pub const UNABLE_TO_DENORMALIZE_OPTIONS_EXCEPTION: &str =
    "Symfony\\UX\\Map\\Exception\\UnableToDenormalizeOptionsException";
/// `Symfony\UX\Map\Exception\UnableToNormalizeOptionsException`.
pub const UNABLE_TO_NORMALIZE_OPTIONS_EXCEPTION: &str =
    "Symfony\\UX\\Map\\Exception\\UnableToNormalizeOptionsException";
/// `Symfony\UX\Map\Exception\Exception`, the interface of the package's
/// exceptions.
pub const EXCEPTION: &str = "Symfony\\UX\\Map\\Exception\\Exception";

/// The parents (classes and interfaces) of the package's exceptions and
/// of the PHP classes they extend.
const PARENTS: &[(&str, &[&str])] = &[
    (
        INVALID_ARGUMENT_EXCEPTION,
        &[
            EXCEPTION,
            "InvalidArgumentException",
            "LogicException",
            "Exception",
            "Throwable",
        ],
    ),
    (
        INCOMPLETE_DSN_EXCEPTION,
        &[
            INVALID_ARGUMENT_EXCEPTION,
            EXCEPTION,
            "InvalidArgumentException",
            "LogicException",
            "Exception",
            "Throwable",
        ],
    ),
    (
        UNSUPPORTED_SCHEME_EXCEPTION,
        &[
            INVALID_ARGUMENT_EXCEPTION,
            EXCEPTION,
            "InvalidArgumentException",
            "LogicException",
            "Exception",
            "Throwable",
        ],
    ),
    (
        LOGIC_EXCEPTION,
        &[EXCEPTION, "LogicException", "Exception", "Throwable"],
    ),
    (
        UNABLE_TO_DENORMALIZE_OPTIONS_EXCEPTION,
        &[
            LOGIC_EXCEPTION,
            EXCEPTION,
            "LogicException",
            "Exception",
            "Throwable",
        ],
    ),
    (
        UNABLE_TO_NORMALIZE_OPTIONS_EXCEPTION,
        &[
            LOGIC_EXCEPTION,
            EXCEPTION,
            "LogicException",
            "Exception",
            "Throwable",
        ],
    ),
    (
        RUNTIME_EXCEPTION,
        &[EXCEPTION, "RuntimeException", "Exception", "Throwable"],
    ),
    (
        "InvalidArgumentException",
        &["LogicException", "Exception", "Throwable"],
    ),
    ("LogicException", &["Exception", "Throwable"]),
    ("RuntimeException", &["Exception", "Throwable"]),
    ("TypeError", &["Error", "Throwable"]),
    ("ArgumentCountError", &["TypeError", "Error", "Throwable"]),
    ("Error", &["Throwable"]),
];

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
    pub fn new(class: &str, message: impl Into<String>) -> Self {
        Self {
            class: class.to_owned(),
            message: message.into(),
            previous: None,
        }
    }

    /// `new InvalidArgumentException($message)` of the package.
    #[must_use]
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(INVALID_ARGUMENT_EXCEPTION, message)
    }

    /// `new LogicException($message)` of the package.
    #[must_use]
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(LOGIC_EXCEPTION, message)
    }

    /// `$e instanceof $class`.
    #[must_use]
    pub fn is_instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.eq_ignore_ascii_case(class)
            || PARENTS.iter().any(|(child, parents)| {
                child.eq_ignore_ascii_case(&self.class)
                    && parents.iter().any(|p| p.eq_ignore_ascii_case(class))
            })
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

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::new(&thrown.class, thrown.message.to_string_lossy().into_owned())
    }
}

impl From<twig::Error> for Error {
    fn from(error: twig::Error) -> Self {
        Self::new(error.class(), String::from_utf8_lossy(error.message()))
    }
}
