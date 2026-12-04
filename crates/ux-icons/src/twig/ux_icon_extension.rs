//! Port of `Symfony\UX\Icons\Twig\UXIconExtension` (internal): the
//! `ux_icon` function, HTML-safe, whose runtime is `UXIconRuntime`.
//!
//! Upstream: symfony/ux-icons src/Twig/UXIconExtension.php

use std::any::Any;

use twig::TwigCallable;
use twig::extension::Extension;

use crate::twig::callables;

/// The extension's class.
pub const EXTENSION: &str = "Symfony\\UX\\Icons\\Twig\\UXIconExtension";

/// `UXIconExtension`. Its runtime, [`crate::twig::ux_icon_runtime::UXIconRuntime`],
/// comes from the environment's runtime loaders, as in PHP.
#[derive(Debug, Clone, Copy, Default)]
pub struct UXIconExtension;

impl Extension for UXIconExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
