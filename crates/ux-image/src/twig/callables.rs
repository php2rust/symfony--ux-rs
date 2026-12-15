//! `ImageExtension::getFunctions()`.
//!
//! The functions and the Rust functions that compiled templates call for
//! them. A build script can include this file to compile templates with
//! the extension's callables, so it only uses `twig`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image src/Twig/ImageExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// The parameters of `renderImage()` and `renderPicture()`.
fn render_parameters() -> Vec<Parameter> {
    vec![
        Parameter::required("src"),
        Parameter::required("alt"),
        Parameter::array_default("options"),
        Parameter::array_default("attributes"),
    ]
}

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "ux_image",
            Some("[Symfony\\UX\\Image\\Twig\\ImageRuntime, renderImage]"),
        )
        .rust(
            "::symfony_ux_image::twig::image_runtime::ux_image_function",
            render_parameters(),
        )
        .safe(&["html"]),
        TwigCallable::function(
            "ux_picture",
            Some("[Symfony\\UX\\Image\\Twig\\ImageRuntime, renderPicture]"),
        )
        .rust(
            "::symfony_ux_image::twig::image_runtime::ux_picture_function",
            render_parameters(),
        )
        .safe(&["html"]),
        TwigCallable::function(
            "ux_image_url",
            Some("[Symfony\\UX\\Image\\Twig\\ImageRuntime, renderUrl]"),
        )
        .rust(
            "::symfony_ux_image::twig::image_runtime::ux_image_url_function",
            vec![
                Parameter::required("src"),
                Parameter::array_default("options"),
            ],
        ),
    ]
}
