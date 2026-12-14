//! `MapExtension::getFunctions()`.
//!
//! The `ux_map` function and the Rust function that compiled templates
//! call for it. A build script can
//! include this file to compile templates with the extension's
//! callables, so it only uses `twig`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Twig/MapExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "ux_map",
            Some("[Symfony\\UX\\Map\\Twig\\MapRuntime, renderMap]"),
        )
        .rust(
            "::symfony_ux_map::twig::map_runtime::ux_map_function",
            vec![
                Parameter::optional_null("map"),
                Parameter::array_default("attributes"),
                Parameter::optional_null("center"),
                Parameter::optional_null("zoom"),
                Parameter::optional_null("markers"),
                Parameter::optional_null("polygons"),
                Parameter::optional_null("polylines"),
                Parameter::optional_null("circles"),
                Parameter::optional_null("rectangles"),
                Parameter::optional_null("minZoom"),
                Parameter::optional_null("maxZoom"),
                Parameter::optional_null("fitBoundsToMarkers"),
            ],
        )
        .safe(&["html"]),
    ]
}
