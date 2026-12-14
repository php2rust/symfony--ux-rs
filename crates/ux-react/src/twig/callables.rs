//! `ReactComponentExtension::getFunctions()`.
//!
//! The callable and the Rust function that compiled templates call for
//! it. It only uses `twig`, so a build script can include it to compile
//! templates with the extension's callables.
//!
//! Upstream: symfony/ux-react src/Twig/ReactComponentExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFunctions()`: `react_component`, `['is_safe' => ['html_attr']]`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "react_component",
            Some("[Symfony\\UX\\React\\Twig\\ReactComponentExtension, renderReactComponent]"),
        )
        .rust(
            "::symfony_ux_react::twig::react_component_extension::render_react_component_function",
            vec![
                Parameter::required("componentName"),
                Parameter::array_default("props"),
                Parameter::array_default("options"),
            ],
        )
        .safe(&["html_attr"]),
    ]
}
