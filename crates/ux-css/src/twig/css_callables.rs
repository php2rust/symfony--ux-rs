//! `CssExtension::getFunctions()`, and the Rust functions that compiled
//! templates call.
//!
//! Upstream: symfony/ux-css src/Twig/CssExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

use crate::twig::css_expression;

/// The callable of `css()`.
const CSS: &str = "Symfony\\UX\\Css\\Twig\\CssRuntime::css";
/// The callable of `cva()`.
const CVA: &str = "Symfony\\UX\\Css\\Twig\\CssRuntime::cva";

/// `css()` that calls `function` of the runtime's module.
pub(super) fn css(function: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::function("css", Some(CSS))
        .rust(&path(function), parameters)
        .safe_callback(css_expression::safe_for)
}

/// `cva()` that calls `function` of the runtime's module.
pub(super) fn cva(function: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::function("cva", Some(CVA)).rust(&path(function), parameters)
}

fn path(function: &str) -> String {
    format!("::symfony_ux_css::twig::css_runtime::{function}")
}

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    let cva_parameters = ["base", "variants", "compoundVariants", "defaultVariants"];
    vec![
        css("css_function", vec![Parameter::required("styles")]),
        cva(
            "cva_function",
            cva_parameters.map(Parameter::array_default).to_vec(),
        ),
    ]
}
