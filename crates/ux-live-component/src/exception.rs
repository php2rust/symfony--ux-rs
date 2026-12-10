//! The `Symfony\UX\LiveComponent\Exception` namespace.
//!
//! Upstream: symfony/ux-live-component src/Exception/HydrationException.php

use php_value::Thrown;

/// `HydrationException::class` (a `BadRequestHttpException`).
pub const HYDRATION_EXCEPTION: &str = "Symfony\\UX\\LiveComponent\\Exception\\HydrationException";

/// `BadRequestHttpException::class`.
pub const BAD_REQUEST_HTTP_EXCEPTION: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException";

/// `new HydrationException($message)`.
#[must_use]
pub fn hydration_exception(message: impl Into<String>) -> Thrown {
    Thrown::new(HYDRATION_EXCEPTION, message.into(), 0)
}

/// `new BadRequestHttpException($message)`.
#[must_use]
pub fn bad_request(message: impl Into<String>) -> Thrown {
    Thrown::new(BAD_REQUEST_HTTP_EXCEPTION, message.into(), 0)
}

/// Whether `thrown` is a `HydrationException`.
#[must_use]
pub fn is_hydration_exception(thrown: &Thrown) -> bool {
    thrown.class.eq_ignore_ascii_case(HYDRATION_EXCEPTION)
}

/// Whether `thrown` is a `BadRequestHttpException` (a
/// `HydrationException` is one).
#[must_use]
pub fn is_bad_request(thrown: &Thrown) -> bool {
    thrown
        .class
        .eq_ignore_ascii_case(BAD_REQUEST_HTTP_EXCEPTION)
        || is_hydration_exception(thrown)
}
