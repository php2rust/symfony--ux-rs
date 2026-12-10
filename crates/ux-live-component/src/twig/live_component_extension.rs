//! Port of `Symfony\UX\LiveComponent\Twig\LiveComponentExtension`
//! (internal): the `component_url` and `live_action` functions, whose
//! runtime is [`LiveComponentRuntime`](super::live_component_runtime::LiveComponentRuntime).
//!
//! A build script can include this file to compile templates with the
//! extension's callables, so it only uses `twig`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Twig/LiveComponentExtension.php

use std::any::Any;

use twig::TwigCallable;
use twig::extension::Extension;
use twig::util::callable_arguments::Parameter;

/// The extension's class.
pub const EXTENSION: &str = "Symfony\\UX\\LiveComponent\\Twig\\LiveComponentExtension";

/// `final class LiveComponentExtension extends AbstractExtension`.
#[derive(Debug, Default, Clone, Copy)]
pub struct LiveComponentExtension;

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "component_url",
            Some("[Symfony\\UX\\LiveComponent\\Twig\\LiveComponentRuntime, getComponentUrl]"),
        )
        .rust(
            "::symfony_ux_live_component::twig::live_component_runtime::component_url_function",
            vec![
                Parameter::required("name"),
                Parameter::array_default("props"),
            ],
        ),
        TwigCallable::function(
            "live_action",
            Some("[Symfony\\UX\\LiveComponent\\Twig\\LiveComponentRuntime, liveAction]"),
        )
        .rust(
            "::symfony_ux_live_component::twig::live_component_runtime::live_action_function",
            vec![
                Parameter::required("actionName"),
                Parameter::array_default("parameters"),
                Parameter::array_default("modifiers"),
                Parameter::optional_null("event"),
            ],
        )
        .safe(&["html_attr"]),
    ]
}

impl Extension for LiveComponentExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn functions(&self) -> Vec<TwigCallable> {
        functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
