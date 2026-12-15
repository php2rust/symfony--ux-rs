//! Port of `Symfony\UX\Cropperjs\Factory\CropperInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-cropperjs src/Factory/CropperInterface.php

use crate::model::crop::Crop;

/// `CropperInterface::class`.
pub const CLASS: &str = "Symfony\\UX\\Cropperjs\\Factory\\CropperInterface";

/// `interface CropperInterface`.
pub trait CropperInterface {
    /// Create a Crop model instance for the given filename.
    ///
    /// This model instance is used to display the Cropperjs UI and
    /// collect the crop details through the form.
    fn create_crop(&self, filename: &str) -> Crop;
}
