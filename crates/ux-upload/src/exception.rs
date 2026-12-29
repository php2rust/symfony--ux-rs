//! The `Symfony\UX\Upload\Exception` namespace: its exceptions, as one
//! error type.
//!
//! Upstream: symfony/ux-upload src/Exception/ExceptionInterface.php src/Exception/InvalidArgumentException.php src/Exception/RuntimeException.php src/Exception/StorageException.php src/Exception/UploadException.php src/Exception/UploadSessionNotFoundException.php src/Exception/ValidationException.php

use std::error::Error as StdError;
use std::fmt;
use std::result::Result as StdResult;
use std::sync::Arc;

use php_value::Thrown;
use php_value::json::JsonError;
use symfony_filesystem::Error as FilesystemError;
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::json_response::JsonResponseError;
use symfony_lock::exception::Exception as LockError;
use symfony_rate_limiter::exception::Error as RateLimiterError;
use symfony_routing::exception::Error as RoutingError;
use symfony_security_csrf::exception::Error as CsrfError;

/// An error of any type, as PHP's `\Throwable`.
pub type Throwable = Arc<dyn StdError + Send + Sync>;

/// What the package returns.
pub type Result<T> = StdResult<T, Error>;

/// What the package throws: a class that implements `ExceptionInterface`,
/// or another exception that passes through.
#[derive(Debug, Clone)]
pub enum Error {
    /// `InvalidArgumentException`.
    InvalidArgument(String),
    /// `StorageException`.
    Storage {
        /// The message.
        message: String,
        /// `getPrevious()`.
        previous: Option<Throwable>,
    },
    /// `UploadException`: an operation on a temporary upload, or an access
    /// to its context, is not valid.
    Upload(String),
    /// `UploadSessionNotFoundException`, with the upload's ID.
    UploadSessionNotFound(String),
    /// `ValidationException`: a limit or an integrity check refused the
    /// upload.
    Validation {
        /// The message.
        message: String,
        /// `getPrevious()`.
        previous: Option<Throwable>,
    },
    /// An exception of symfony/http-foundation.
    HttpFoundation(Box<HttpError>),
    /// An exception of PHP or of another package.
    Thrown(Box<Thrown>),
    /// Any other error, such as the error of an event listener.
    Other(Throwable),
}

impl Error {
    /// `new StorageException($message)`.
    #[must_use]
    pub fn storage(message: impl Into<String>) -> Self {
        Self::Storage {
            message: message.into(),
            previous: None,
        }
    }

    /// `new StorageException($message, 0, $previous)`.
    #[must_use]
    pub fn storage_with(message: impl Into<String>, previous: Throwable) -> Self {
        Self::Storage {
            message: message.into(),
            previous: Some(previous),
        }
    }

    /// `new ValidationException($message)`.
    #[must_use]
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            message: message.into(),
            previous: None,
        }
    }

    /// An exception of another class.
    #[must_use]
    pub fn thrown(class: &str, message: impl Into<String>) -> Self {
        Self::Thrown(Box::new(Thrown::new(class, message.into(), 0)))
    }

    /// PHP's own `\InvalidArgumentException`.
    #[must_use]
    pub(crate) fn php_invalid_argument(message: &str) -> Self {
        Self::thrown("InvalidArgumentException", message)
    }

    /// The error of `json_encode()` and `json_decode()` with
    /// `JSON_THROW_ON_ERROR`.
    #[must_use]
    pub(crate) fn json(error: JsonError) -> Self {
        Self::Thrown(Box::new(Thrown::new(
            "JsonException",
            error.message(),
            error.code(),
        )))
    }

    /// The error that a listener or another service returned. An error of
    /// this package stays what it is, as in PHP.
    #[must_use]
    pub fn from_boxed(error: Box<dyn StdError + Send + Sync>) -> Self {
        match error.downcast::<Self>() {
            Ok(error) => *error,
            Err(error) => Self::from_shared(Arc::from(error)),
        }
    }

    /// As [`Self::from_boxed()`], for a shared error.
    #[must_use]
    pub fn from_shared(error: Throwable) -> Self {
        if let Some(error) = error.downcast_ref::<Self>() {
            return error.clone();
        }
        if let Some(error) = error.downcast_ref::<HttpError>() {
            return error.clone().into();
        }
        if let Some(thrown) = error.downcast_ref::<Thrown>() {
            return thrown.clone().into();
        }
        Self::Other(error)
    }

    /// The PHP class; `None` for an error that is no PHP exception.
    #[must_use]
    pub fn class(&self) -> Option<&str> {
        match self {
            Self::InvalidArgument(_) => {
                Some("Symfony\\UX\\Upload\\Exception\\InvalidArgumentException")
            }
            Self::Storage { .. } => Some("Symfony\\UX\\Upload\\Exception\\StorageException"),
            Self::Upload(_) => Some("Symfony\\UX\\Upload\\Exception\\UploadException"),
            Self::UploadSessionNotFound(_) => {
                Some("Symfony\\UX\\Upload\\Exception\\UploadSessionNotFoundException")
            }
            Self::Validation { .. } => Some("Symfony\\UX\\Upload\\Exception\\ValidationException"),
            Self::HttpFoundation(error) => Some(error.class().name()),
            Self::Thrown(thrown) => Some(&thrown.class),
            Self::Other(_) => None,
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> String {
        self.to_string()
    }

    /// `getPrevious()` of a [`Self::Storage`] or [`Self::Validation`] error.
    #[must_use]
    pub const fn previous(&self) -> Option<&Throwable> {
        match self {
            Self::Storage { previous, .. } | Self::Validation { previous, .. } => previous.as_ref(),
            _ => None,
        }
    }

    /// `$e instanceof ExceptionInterface`.
    #[must_use]
    pub const fn is_package_exception(&self) -> bool {
        !matches!(
            self,
            Self::HttpFoundation(_) | Self::Thrown(_) | Self::Other(_)
        )
    }

    /// The exception as a PHP value function throws it.
    #[must_use]
    pub fn to_thrown(&self) -> Thrown {
        match self {
            Self::Thrown(thrown) => (**thrown).clone(),
            _ => Thrown::new(
                self.class().unwrap_or("RuntimeException"),
                self.message(),
                0,
            ),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message)
            | Self::Storage { message, .. }
            | Self::Upload(message)
            | Self::Validation { message, .. } => f.write_str(message),
            Self::UploadSessionNotFound(upload_id) => {
                write!(f, "Upload session \"{upload_id}\" not found or expired.")
            }
            Self::HttpFoundation(error) => f.write_str(&error.message().to_string_lossy()),
            Self::Thrown(thrown) => f.write_str(&thrown.message.to_string_lossy()),
            Self::Other(error) => error.fmt(f),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Storage {
                previous: Some(previous),
                ..
            }
            | Self::Validation {
                previous: Some(previous),
                ..
            } => Some(&**previous),
            Self::Other(error) => error.source(),
            _ => None,
        }
    }
}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::Thrown(Box::new(thrown))
    }
}

impl From<HttpError> for Error {
    fn from(error: HttpError) -> Self {
        Self::HttpFoundation(Box::new(error))
    }
}

impl From<JsonResponseError> for Error {
    fn from(error: JsonResponseError) -> Self {
        match error {
            JsonResponseError::Exception(exception)
            | JsonResponseError::JsonWithPrevious { exception, .. } => exception.into(),
            JsonResponseError::Thrown(thrown) => thrown.into(),
        }
    }
}

impl From<FilesystemError> for Error {
    fn from(error: FilesystemError) -> Self {
        Thrown::new(error.class().name(), error.message().to_vec(), 0).into()
    }
}

impl From<LockError> for Error {
    fn from(error: LockError) -> Self {
        error.to_thrown().into()
    }
}

impl From<RateLimiterError> for Error {
    fn from(error: RateLimiterError) -> Self {
        Self::thrown(error.class(), error.message())
    }
}

impl From<CsrfError> for Error {
    fn from(error: CsrfError) -> Self {
        Self::thrown(&error.class_name(), error.message())
    }
}

impl From<RoutingError> for Error {
    fn from(error: RoutingError) -> Self {
        Thrown::new(error.class().name(), error.message().to_vec(), 0).into()
    }
}
