//! `ImageExtension`: the `ux_image()`, `ux_picture()` and
//! `ux_image_url()` Twig functions.
//!
//! Upstream: symfony/ux-image src/Twig/ImageExtension.php

/// `final class ImageExtension extends AbstractExtension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImageExtension;

impl ImageExtension {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Twig\\ImageExtension";
}
