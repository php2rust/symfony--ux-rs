//! `ChartExtension::getFunctions()`.
//!
//! The callable and the Rust function that compiled templates call for
//! it. It only uses `twig`, so a build script can include it to compile
//! templates with the extension's callables.
//!
//! Upstream: symfony/ux-chartjs src/Twig/ChartExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFunctions()`: `render_chart`, `['is_safe' => ['html']]`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "render_chart",
            Some("[Symfony\\UX\\Chartjs\\Twig\\ChartExtension, renderChart]"),
        )
        .rust(
            "::symfony_ux_chartjs::twig::chart_extension::render_chart_function",
            vec![
                Parameter::required("chart"),
                Parameter::array_default("attributes"),
            ],
        )
        .safe(&["html"]),
    ]
}
