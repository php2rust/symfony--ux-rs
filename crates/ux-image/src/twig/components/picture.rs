//! `Picture`: backs the `<twig:ux:picture>` component.
//!
//! Upstream: symfony/ux-image src/Twig/Components/Picture.php

/// `final class Picture`.
#[derive(Debug, Clone)]
pub struct Picture;

impl Picture {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Twig\\Components\\Picture";
}
