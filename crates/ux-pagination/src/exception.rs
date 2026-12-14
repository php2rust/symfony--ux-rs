//! The package's exceptions (`Symfony\UX\Pagination\Exception\*`), and the
//! exceptions it lets through (the router's, and what a user callable
//! throws).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Exception/ExceptionInterface.php src/Exception/InvalidArgumentException.php src/Exception/InvalidCursorException.php src/Exception/NavigationTooLargeException.php src/Exception/OffsetLimitExceededException.php src/Exception/OutOfRangePageException.php src/Exception/RuntimeException.php src/Exception/UnsupportedDoctrineQueryException.php

use std::error::Error as StdError;
use std::{fmt, result};

use php_value::Thrown;
use symfony_routing::exception::Error as RoutingError;

/// `Symfony\UX\Pagination\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str = "Symfony\\UX\\Pagination\\Exception\\ExceptionInterface";

/// `Symfony\UX\Pagination\Exception\InvalidArgumentException`.
pub const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\UX\\Pagination\\Exception\\InvalidArgumentException";

/// `Symfony\UX\Pagination\Exception\InvalidCursorException`.
pub const INVALID_CURSOR_EXCEPTION: &str =
    "Symfony\\UX\\Pagination\\Exception\\InvalidCursorException";

/// `Symfony\UX\Pagination\Exception\NavigationTooLargeException`.
pub const NAVIGATION_TOO_LARGE_EXCEPTION: &str =
    "Symfony\\UX\\Pagination\\Exception\\NavigationTooLargeException";

/// `Symfony\UX\Pagination\Exception\OffsetLimitExceededException`.
pub const OFFSET_LIMIT_EXCEEDED_EXCEPTION: &str =
    "Symfony\\UX\\Pagination\\Exception\\OffsetLimitExceededException";

/// `Symfony\UX\Pagination\Exception\OutOfRangePageException`.
pub const OUT_OF_RANGE_PAGE_EXCEPTION: &str =
    "Symfony\\UX\\Pagination\\Exception\\OutOfRangePageException";

/// `Symfony\UX\Pagination\Exception\RuntimeException`.
pub const RUNTIME_EXCEPTION: &str = "Symfony\\UX\\Pagination\\Exception\\RuntimeException";

/// `Symfony\UX\Pagination\Exception\UnsupportedDoctrineQueryException`.
pub const UNSUPPORTED_DOCTRINE_QUERY_EXCEPTION: &str =
    "Symfony\\UX\\Pagination\\Exception\\UnsupportedDoctrineQueryException";

/// `Symfony\Component\HttpKernel\Exception\BadRequestHttpException`.
const BAD_REQUEST_HTTP_EXCEPTION: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException";

/// `Symfony\Component\HttpKernel\Exception\NotFoundHttpException`.
const NOT_FOUND_HTTP_EXCEPTION: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException";

/// `Symfony\Component\HttpKernel\Exception\HttpException`.
const HTTP_EXCEPTION: &str = "Symfony\\Component\\HttpKernel\\Exception\\HttpException";

/// `Symfony\Component\HttpKernel\Exception\HttpExceptionInterface`.
const HTTP_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\HttpExceptionInterface";

/// What the package throws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `InvalidArgumentException`.
    InvalidArgument(String),
    /// `RuntimeException`.
    Runtime(String),
    /// `InvalidCursorException` (HTTP 400), with its previous exception.
    InvalidCursor {
        /// The message (`'Invalid cursor value.'` by default).
        message: String,
        /// `$previous`.
        previous: Option<Box<Self>>,
    },
    /// `NavigationTooLargeException`.
    NavigationTooLarge {
        /// `$requestedPages`.
        requested_pages: i64,
        /// `$maximumPages`.
        maximum_pages: i64,
    },
    /// `OffsetLimitExceededException` (HTTP 400).
    OffsetLimitExceeded {
        /// `$page`.
        page: i64,
        /// `$perPage`.
        per_page: i64,
        /// `$maximumOffset`.
        maximum_offset: i64,
    },
    /// `OutOfRangePageException` (HTTP 404).
    OutOfRangePage {
        /// `$requestedPage`.
        requested_page: i64,
        /// `$lastPage`.
        last_page: i64,
    },
    /// `UnsupportedDoctrineQueryException`.
    UnsupportedDoctrineQuery(String),
    /// The HTTP kernel's `BadRequestHttpException` (HTTP 400), for a page
    /// parameter that is not a positive integer.
    BadRequestHttp {
        /// The message.
        message: String,
        /// `$previous`: http-foundation's exception, as class and message.
        previous: Option<Box<Self>>,
    },
    /// An exception of the router, passed on.
    Routing(RoutingError),
    /// What a PHP callable (or another object) threw, passed on.
    Thrown {
        /// `$e::class`.
        class: String,
        /// `$e->getMessage()`.
        message: String,
    },
}

impl Error {
    /// `new InvalidArgumentException($message)`.
    #[must_use]
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::InvalidArgument(message.into())
    }

    /// `new RuntimeException($message)`.
    #[must_use]
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::Runtime(message.into())
    }

    /// `new InvalidCursorException($message, $previous)`.
    #[must_use]
    pub fn invalid_cursor(message: impl Into<String>, previous: Option<Self>) -> Self {
        Self::InvalidCursor {
            message: message.into(),
            previous: previous.map(Box::new),
        }
    }

    /// `new InvalidCursorException()`: `'Invalid cursor value.'`.
    #[must_use]
    pub fn invalid_cursor_value() -> Self {
        Self::invalid_cursor("Invalid cursor value.", None)
    }

    /// The classes and interfaces the exception is an instance of, its
    /// own class first.
    #[must_use]
    pub fn ancestry(&self) -> Vec<&str> {
        match self {
            Self::InvalidArgument(_) => vec![
                INVALID_ARGUMENT_EXCEPTION,
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Runtime(_) => vec![
                RUNTIME_EXCEPTION,
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::InvalidCursor { .. } | Self::OffsetLimitExceeded { .. } => vec![
                if matches!(self, Self::InvalidCursor { .. }) {
                    INVALID_CURSOR_EXCEPTION
                } else {
                    OFFSET_LIMIT_EXCEEDED_EXCEPTION
                },
                EXCEPTION_INTERFACE,
                BAD_REQUEST_HTTP_EXCEPTION,
                HTTP_EXCEPTION,
                HTTP_EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::NavigationTooLarge { .. } => vec![
                NAVIGATION_TOO_LARGE_EXCEPTION,
                EXCEPTION_INTERFACE,
                "LengthException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::OutOfRangePage { .. } => vec![
                OUT_OF_RANGE_PAGE_EXCEPTION,
                EXCEPTION_INTERFACE,
                NOT_FOUND_HTTP_EXCEPTION,
                HTTP_EXCEPTION,
                HTTP_EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::UnsupportedDoctrineQuery(_) => vec![
                UNSUPPORTED_DOCTRINE_QUERY_EXCEPTION,
                EXCEPTION_INTERFACE,
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::BadRequestHttp { .. } => vec![
                BAD_REQUEST_HTTP_EXCEPTION,
                HTTP_EXCEPTION,
                HTTP_EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::Routing(error) => error.class().ancestry().to_vec(),
            Self::Thrown { class, .. } => vec![class.as_str()],
        }
    }

    /// `$e::class`.
    #[must_use]
    pub fn class(&self) -> &str {
        self.ancestry()[0]
    }

    /// `$e instanceof $class` (case-insensitive, without a leading
    /// backslash).
    #[must_use]
    pub fn is_instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.ancestry()
            .iter()
            .any(|parent| parent.eq_ignore_ascii_case(class))
    }

    /// `$e->getMessage()`.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::InvalidArgument(message)
            | Self::Runtime(message)
            | Self::UnsupportedDoctrineQuery(message)
            | Self::InvalidCursor { message, .. }
            | Self::BadRequestHttp { message, .. }
            | Self::Thrown { message, .. } => message.clone(),
            Self::NavigationTooLarge {
                requested_pages,
                maximum_pages,
            } => format!(
                "Cannot render {requested_pages} pagination links: full navigation is limited to {maximum_pages} pages. Use sliding() or increase the explicit full() limit."
            ),
            Self::OffsetLimitExceeded {
                page,
                per_page,
                maximum_offset,
            } => format!(
                "Page {page} with {per_page} items per page exceeds the configured maximum offset of {maximum_offset}. Use cursor pagination with $paginator->cursor($source)->orderBy(...)->paginate(), or raise maxOffset() explicitly."
            ),
            Self::OutOfRangePage {
                requested_page,
                last_page,
            } => format!("Page {requested_page} is out of range. Last page is {last_page}."),
            Self::Routing(error) => error.message().to_string_lossy().into_owned(),
        }
    }

    /// `$e->getStatusCode()` of the HTTP exceptions.
    #[must_use]
    pub const fn status_code(&self) -> Option<u16> {
        match self {
            Self::InvalidCursor { .. }
            | Self::OffsetLimitExceeded { .. }
            | Self::BadRequestHttp { .. } => Some(400),
            Self::OutOfRangePage { .. } => Some(404),
            _ => None,
        }
    }

    /// `$e->getPrevious()`.
    #[must_use]
    pub fn previous(&self) -> Option<&Self> {
        match self {
            Self::InvalidCursor { previous, .. } | Self::BadRequestHttp { previous, .. } => {
                previous.as_deref()
            }
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl StdError for Error {}

impl From<RoutingError> for Error {
    fn from(error: RoutingError) -> Self {
        Self::Routing(error)
    }
}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::Thrown {
            class: thrown.class.clone(),
            message: thrown.message.to_string_lossy().into_owned(),
        }
    }
}

impl From<Error> for Thrown {
    fn from(error: Error) -> Self {
        Self::new(error.class().to_owned(), error.message(), 0)
    }
}

/// What the package's functions return.
pub type Result<T, E = Error> = result::Result<T, E>;
