//! Port of `Symfony\UX\Cropperjs\Intervention\InterventionImage`: the
//! major version of intervention/image that is installed.
//!
//! PHP finds the version from the methods of `ImageManager`. The port
//! has one version: the stand-in of intervention/image 4
//! ([`super::image_manager`]), so [`InterventionImage::major()`] is
//! always [`InterventionImage::V4`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-cropperjs src/Intervention/InterventionImage.php

/// `final class InterventionImage`.
#[derive(Debug, Clone, Copy, Default)]
pub struct InterventionImage;

impl InterventionImage {
    /// `InterventionImage::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Cropperjs\\Intervention\\InterventionImage";

    /// `InterventionImage::V2`.
    pub const V2: i64 = 2;

    /// `InterventionImage::V3`.
    pub const V3: i64 = 3;

    /// `InterventionImage::V4`.
    pub const V4: i64 = 4;

    /// `major()`: `ImageManager::usingDriver()` exists, so 4.
    #[must_use]
    pub const fn major() -> i64 {
        Self::V4
    }

    /// `supportsDriverClasses()`: drivers are passed as class names from
    /// v3 onwards, and as plain names in v2.
    #[must_use]
    pub const fn supports_driver_classes() -> bool {
        Self::V2 != Self::major()
    }
}
