//! `ImageExtension` (internal): the `ux_image()`, `ux_picture()` and
//! `ux_image_url()` Twig functions, whose runtime is
//! [`super::image_runtime::ImageRuntime`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image src/Twig/ImageExtension.php

use std::any::Any;

use twig::TwigCallable;
use twig::extension::Extension;

use super::callables;

/// `final class ImageExtension extends AbstractExtension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImageExtension;

impl ImageExtension {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Twig\\ImageExtension";
}

impl Extension for ImageExtension {
    fn name(&self) -> &'static str {
        Self::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
