//! The `Symfony\UX\LiveComponent\Exception` namespace.
//!
//! Upstream: symfony/ux-live-component src/Exception/HydrationException.php

use php_value::Thrown;
use symfony_http_kernel::exception::{HttpArgs, HttpException};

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

/// `UnprocessableEntityHttpException::class`.
pub const UNPROCESSABLE_ENTITY_HTTP_EXCEPTION: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\UnprocessableEntityHttpException";

/// The kernel's exception for a PHP exception that a component method or
/// the hydrator threw.
///
/// An `UnprocessableEntityHttpException` (what
/// `ComponentWithFormTrait::submitForm()` throws), a
/// `BadRequestHttpException` and a `HydrationException` keep their status
/// code.
#[must_use]
pub fn http_exception(thrown: &Thrown) -> Option<HttpException> {
    let args = || HttpArgs {
        message: thrown.message.clone(),
        code: thrown.code,
        ..HttpArgs::default()
    };
    if thrown
        .class
        .eq_ignore_ascii_case(UNPROCESSABLE_ENTITY_HTTP_EXCEPTION)
    {
        Some(HttpException::unprocessable_entity(args()))
    } else if is_hydration_exception(thrown) {
        Some(HttpException::subclass(HYDRATION_EXCEPTION, 400, args()))
    } else if is_bad_request(thrown) {
        Some(HttpException::bad_request(args()))
    } else {
        None
    }
}
