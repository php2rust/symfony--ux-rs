//! `ImageRuntime`: renders the Twig functions.
//!
//! Upstream: symfony/ux-image src/Twig/ImageRuntime.php

/// `final class ImageRuntime implements RuntimeExtensionInterface`.
#[derive(Debug, Clone)]
pub struct ImageRuntime;

impl ImageRuntime {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Twig\\ImageRuntime";
}
