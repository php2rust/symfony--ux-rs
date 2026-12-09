//! `ComponentExtension::getFunctions()`.
//!
//! The `component`, `provide` and `inject` functions and the Rust
//! functions that compiled templates call for them. A build script can
//! include this file to compile templates with the extension's callables,
//! so it only uses `twig`.
//!
//! Upstream: symfony/ux-twig-component src/Twig/ComponentExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "component",
            Some("[Symfony\\UX\\TwigComponent\\Twig\\ComponentRuntime, render]"),
        )
        .rust(
            "::symfony_ux_twig_component::twig::component_runtime::component_function",
            vec![
                Parameter::required("name"),
                Parameter::array_default("props"),
            ],
        )
        .safe(&["all"]),
        TwigCallable::function(
            "provide",
            Some("[Symfony\\UX\\TwigComponent\\Twig\\ComponentRuntime, provide]"),
        )
        .rust(
            "::symfony_ux_twig_component::twig::component_runtime::provide_function",
            vec![Parameter::required("key"), Parameter::required("value")],
        ),
        TwigCallable::function(
            "inject",
            Some("[Symfony\\UX\\TwigComponent\\Twig\\ComponentRuntime, inject]"),
        )
        .rust(
            "::symfony_ux_twig_component::twig::component_runtime::inject_function",
            vec![
                Parameter::required("key"),
                Parameter::optional_null("default"),
            ],
        ),
    ]
}
