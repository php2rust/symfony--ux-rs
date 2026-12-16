//! `SecurityTwigStubExtension::getFunctions()`: `logout_path`,
//! `logout_url` and `csrf_token`, with the Rust functions compiled
//! templates call. The build script includes this file to compile the
//! kits' templates, so it only uses `twig`.
//!
//! Upstream: symfony/ux-toolkit tests/Fixtures/SecurityTwigStubExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function("logout_path", Some("Closure")).rust(
            "crate::fixtures::security_twig_stub_extension::logout_path",
            vec![Parameter::optional_null("key")],
        ),
        TwigCallable::function("logout_url", Some("Closure")).rust(
            "crate::fixtures::security_twig_stub_extension::logout_url",
            vec![Parameter::optional_null("key")],
        ),
        TwigCallable::function("csrf_token", Some("Closure")).rust(
            "crate::fixtures::security_twig_stub_extension::csrf_token",
            vec![Parameter::required("tokenId")],
        ),
    ]
}
