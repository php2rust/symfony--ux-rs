//! `StimulusTwigExtension::getFunctions()` and `getFilters()`.
//!
//! The callables and the Rust functions that compiled templates call for
//! them. The build script includes this file too, to compile the test
//! templates with the extension's callables, so it only uses `twig`.
//!
//! Upstream: symfony/stimulus-bundle src/Twig/StimulusTwigExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// The runtime functions, as compiled templates name them.
const RUNTIME: &str = "::symfony_stimulus_bundle::twig::stimulus_twig_extension";

/// The PHP callable `[StimulusTwigExtension, $method]`.
fn php_callable(method: &str) -> String {
    format!("[Symfony\\UX\\StimulusBundle\\Twig\\StimulusTwigExtension, {method}]")
}

/// A function or filter of the extension: its PHP method, the Rust
/// function, its parameters, and `['is_safe' => ['html_attr']]`.
fn callable(
    make: fn(&str, Option<&str>) -> TwigCallable,
    name: &str,
    method: &str,
    function: &str,
    parameters: Vec<Parameter>,
) -> TwigCallable {
    make(name, Some(&php_callable(method)))
        .rust(&format!("{RUNTIME}::{function}"), parameters)
        .safe(&["html_attr"])
}

fn function(name: &str, callable: Option<&str>) -> TwigCallable {
    TwigCallable::function(name, callable)
}

fn filter(name: &str, callable: Option<&str>) -> TwigCallable {
    TwigCallable::filter(name, callable)
}

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        callable(
            function,
            "stimulus_controller",
            "renderStimulusController",
            "render_stimulus_controller_function",
            vec![
                Parameter::required("controllerName"),
                Parameter::array_default("controllerValues"),
                Parameter::array_default("controllerClasses"),
                Parameter::array_default("controllerOutlets"),
            ],
        ),
        callable(
            function,
            "stimulus_action",
            "renderStimulusAction",
            "render_stimulus_action_function",
            vec![
                Parameter::required("controllerName"),
                Parameter::optional_null("actionName"),
                Parameter::optional_null("eventName"),
                Parameter::array_default("parameters"),
            ],
        ),
        callable(
            function,
            "stimulus_target",
            "renderStimulusTarget",
            "render_stimulus_target_function",
            vec![
                Parameter::required("controllerName"),
                Parameter::optional_null("targetNames"),
            ],
        ),
    ]
}

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    vec![
        callable(
            filter,
            "stimulus_controller",
            "appendStimulusController",
            "append_stimulus_controller_filter",
            vec![
                Parameter::required("stimulusAttributes"),
                Parameter::required("controllerName"),
                Parameter::array_default("controllerValues"),
                Parameter::array_default("controllerClasses"),
                Parameter::array_default("controllerOutlets"),
            ],
        ),
        callable(
            filter,
            "stimulus_action",
            "appendStimulusAction",
            "append_stimulus_action_filter",
            vec![
                Parameter::required("stimulusAttributes"),
                Parameter::required("controllerName"),
                Parameter::required("actionName"),
                Parameter::optional_null("eventName"),
                Parameter::array_default("parameters"),
            ],
        ),
        callable(
            filter,
            "stimulus_target",
            "appendStimulusTarget",
            "append_stimulus_target_filter",
            vec![
                Parameter::required("stimulusAttributes"),
                Parameter::required("controllerName"),
                Parameter::optional_null("targetNames"),
            ],
        ),
    ]
}
