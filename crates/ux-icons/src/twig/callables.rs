//! `UXIconExtension::getFunctions()`.
//!
//! The `ux_icon` function and the Rust function that compiled templates
//! call for it. A build script can include this file to compile templates
//! with the extension's callables, so it only uses `twig`.
//!
//! Upstream: symfony/ux-icons src/Twig/UXIconExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "ux_icon",
            Some("[Symfony\\UX\\Icons\\Twig\\UXIconRuntime, renderIcon]"),
        )
        .rust(
            "::symfony_ux_icons::twig::ux_icon_runtime::ux_icon_function",
            vec![
                Parameter::required("name"),
                Parameter::array_default("attributes"),
            ],
        )
        .safe(&["html"]),
    ]
}
