//! Port of `Symfony\UX\Map\Test\RendererFactoryTestCase`: the checks
//! every renderer factory's tests run on its data providers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Test/RendererFactoryTestCase.php

#![expect(
    clippy::panic,
    reason = "test helpers: a failed check is a test failure"
)]

use crate::error::UNSUPPORTED_SCHEME_EXCEPTION;
use crate::renderer::dsn::Dsn;
use crate::renderer::renderer_factory_interface::RendererFactoryInterface;

/// `testSupports($expected, $dsn)`.
///
/// # Panics
///
/// When the DSN is invalid or `supports()` does not give `expected`.
pub fn test_supports(factory: &dyn RendererFactoryInterface, expected: bool, dsn: &str) {
    let dsn = Dsn::new(dsn).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(expected, factory.supports(&dsn));
}

/// `testCreate($expected, $dsn)`: `(string) $factory->create($dsn)`.
///
/// # Panics
///
/// When the DSN is invalid, `create()` fails, or the renderer is not
/// `expected` as a string.
pub fn test_create(factory: &dyn RendererFactoryInterface, expected: &str, dsn: &str) {
    let dsn = Dsn::new(dsn).unwrap_or_else(|e| panic!("{e}"));
    let renderer = factory.create(&dsn).unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(expected, renderer.to_php_string());
}

/// `testUnsupportedSchemeException($dsn, $message)`.
///
/// # Panics
///
/// When the DSN is invalid, or `create()` does not throw an
/// `UnsupportedSchemeException` (with the message, when given).
pub fn test_unsupported_scheme_exception(
    factory: &dyn RendererFactoryInterface,
    dsn: &str,
    message: Option<&str>,
) {
    let dsn = Dsn::new(dsn).unwrap_or_else(|e| panic!("{e}"));

    let Err(error) = factory.create(&dsn) else {
        panic!(
            "Failed asserting that exception of type \"{UNSUPPORTED_SCHEME_EXCEPTION}\" is thrown."
        );
    };
    assert!(
        error.is_instance_of(UNSUPPORTED_SCHEME_EXCEPTION),
        "{}: {}",
        error.class,
        error.message
    );
    if let Some(message) = message {
        assert!(
            error.message.contains(message),
            "{:?} does not contain {message:?}",
            error.message
        );
    }
}
