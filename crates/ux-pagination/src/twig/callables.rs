//! The `ux_pagination` function of `PaginationExtension`.
//!
//! `#[AsTwigFunction('ux_pagination', isSafe: ['html'])]`. A build
//! script can include this file to compile templates with the function,
//! so it only uses `twig`.
//!
//! Upstream: symfony/ux-pagination src/Twig/PaginationExtension.php

use twig::util::callable_arguments::Parameter;
use twig::{Attr, TwigCallable};

/// The functions.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "ux_pagination",
            Some("[Symfony\\UX\\Pagination\\Twig\\PaginationExtension, renderPagination]"),
        )
        .rust(
            "::symfony_ux_pagination::twig::pagination_extension::ux_pagination_function",
            vec![
                Parameter::required("pagination"),
                Parameter::array_default("attributes"),
                Parameter::optional_null("theme"),
                Parameter::with_default("showInfo", Attr::Bool(true)),
                Parameter::array_default("navigationAttributes"),
                Parameter::array_default("linkAttributes"),
            ],
        )
        .safe(&["html"]),
    ]
}
