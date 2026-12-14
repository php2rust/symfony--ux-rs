//! `UXCalendarLinkExtension::getFunctions()`.
//!
//! The `ux_calendar_link` and `ux_calendar_links` functions and the Rust
//! functions that compiled templates call for them. A build script can include this file to
//! compile templates with the extension's callables, so it only uses
//! `twig`.
//!
//! Upstream: symfony/ux-calendar-link src/Twig/UXCalendarLinkExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "ux_calendar_link",
            Some("[Symfony\\UX\\CalendarLink\\Twig\\UXCalendarLinkRuntime, link]"),
        )
        .rust(
            "::symfony_ux_calendar_link::twig::ux_calendar_link_runtime::link_function",
            vec![
                Parameter::required("event"),
                Parameter::required("provider"),
            ],
        ),
        TwigCallable::function(
            "ux_calendar_links",
            Some("[Symfony\\UX\\CalendarLink\\Twig\\UXCalendarLinkRuntime, links]"),
        )
        .rust(
            "::symfony_ux_calendar_link::twig::ux_calendar_link_runtime::links_function",
            vec![Parameter::required("event")],
        ),
    ]
}
