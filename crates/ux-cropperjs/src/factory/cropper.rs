//! Port of `Symfony\UX\Cropperjs\Factory\Cropper`: makes the [`Crop`] of
//! a file, on the bundle's image manager.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-cropperjs src/Factory/Cropper.php

use crate::factory::cropper_interface::CropperInterface;
use crate::intervention::image_manager::ImageManager;
use crate::model::crop::Crop;

/// `Cropper::class`.
pub const CLASS: &str = "Symfony\\UX\\Cropperjs\\Factory\\Cropper";

/// `class Cropper implements CropperInterface`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cropper {
    image_manager: ImageManager,
}

impl Cropper {
    /// `new Cropper($imageManager)`.
    #[must_use]
    pub const fn new(image_manager: ImageManager) -> Self {
        Self { image_manager }
    }
}

impl CropperInterface for Cropper {
    /// `createCrop($filename)`.
    fn create_crop(&self, filename: &str) -> Crop {
        Crop::new(self.image_manager, filename)
    }
}
