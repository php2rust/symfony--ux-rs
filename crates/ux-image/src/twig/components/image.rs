//! `Image`: backs the `<twig:ux:image>` component.
//!
//! Upstream: symfony/ux-image src/Twig/Components/Image.php

/// `final class Image`.
#[derive(Debug, Clone)]
pub struct Image;

impl Image {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Twig\\Components\\Image";
}
