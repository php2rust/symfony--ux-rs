//! A stand-in for the part of intervention/image 4.4.3 that the package uses.
//!
//! `ImageManager::usingDriver()` and `decodeBinary()`, and what a driver
//! gives: [`DriverInterface`] and [`ImageInterface`]. [`super::gd`] is the
//! GD driver. A program can give its own driver, for example one on
//! `ImageMagick` or libvips, as the service of `cropperjs.driver_service`.
//!
//! The exceptions have intervention/image's classes and messages.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "PHP objects are shared: each crop has the driver of the image manager (Arc)"
)]

use std::fmt;
use std::sync::Arc;

use php_value::Thrown;

use super::gd::Gd;

/// `Intervention\Image\ImageManager`.
pub const IMAGE_MANAGER: &str = "Intervention\\Image\\ImageManager";

/// `Intervention\Image\Drivers\Gd\Driver`.
pub const GD_DRIVER: &str = "Intervention\\Image\\Drivers\\Gd\\Driver";

/// `Intervention\Image\Drivers\Imagick\Driver`.
pub const IMAGICK_DRIVER: &str = "Intervention\\Image\\Drivers\\Imagick\\Driver";

/// `Intervention\Image\Drivers\Vips\Driver` (intervention/image-driver-vips,
/// which is not installed).
pub const VIPS_DRIVER: &str = "Intervention\\Image\\Drivers\\Vips\\Driver";

/// `Intervention\Image\Interfaces\DriverInterface`.
pub const DRIVER_INTERFACE: &str = "Intervention\\Image\\Interfaces\\DriverInterface";

/// `Intervention\Image\Exceptions\InvalidArgumentException`.
pub const INVALID_ARGUMENT_EXCEPTION: &str =
    "Intervention\\Image\\Exceptions\\InvalidArgumentException";

/// `Intervention\Image\Exceptions\NotSupportedException`.
pub const NOT_SUPPORTED_EXCEPTION: &str = "Intervention\\Image\\Exceptions\\NotSupportedException";

/// `Intervention\Image\Exceptions\ImageDecoderException`.
pub const IMAGE_DECODER_EXCEPTION: &str = "Intervention\\Image\\Exceptions\\ImageDecoderException";

/// `Intervention\Image\Exceptions\MissingDependencyException`.
pub const MISSING_DEPENDENCY_EXCEPTION: &str =
    "Intervention\\Image\\Exceptions\\MissingDependencyException";

/// `Intervention\Image\Exceptions\ModifierException`.
pub const MODIFIER_EXCEPTION: &str = "Intervention\\Image\\Exceptions\\ModifierException";

/// `Intervention\Image\Exceptions\EncoderException`.
pub const ENCODER_EXCEPTION: &str = "Intervention\\Image\\Exceptions\\EncoderException";

/// An exception of intervention/image.
pub(super) fn thrown(class: &str, message: impl Into<String>) -> Thrown {
    Thrown::new(class, message.into(), 0)
}

/// `Intervention\Image\Interfaces\DriverInterface`: what decodes images.
pub trait DriverInterface: fmt::Debug + Send + Sync {
    /// The PHP class name of the driver.
    fn class(&self) -> &str;

    /// `decodeBinary($binary)` of an image manager with this driver.
    ///
    /// # Errors
    ///
    /// The exception for data that the driver cannot decode.
    fn decode_binary(&self, binary: &[u8]) -> Result<Box<dyn ImageInterface>, Thrown>;
}

/// `Intervention\Image\Interfaces\ImageInterface`: the methods that a crop
/// calls. An image with more than one frame changes all of them.
pub trait ImageInterface: fmt::Debug {
    /// `width()`.
    fn width(&self) -> u32;

    /// `height()`.
    fn height(&self) -> u32;

    /// `crop($width, $height, $x, $y)`: the areas outside of the image get
    /// the background colour of the driver.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a width or height below 1.
    fn crop(&mut self, width: i64, height: i64, x: i64, y: i64) -> Result<(), Thrown>;

    /// `scaleDown($width, $height)`: resizes to fit in the size, keeping
    /// the aspect ratio, never larger than the image.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a width or height below 1.
    fn scale_down(&mut self, width: i64, height: i64) -> Result<(), Thrown>;

    /// `rotate($angle)`: turns clockwise.
    ///
    /// # Errors
    ///
    /// The exception when the driver cannot turn the image.
    fn rotate(&mut self, angle: f64) -> Result<(), Thrown>;

    /// `encodeUsingFileExtension($extension, quality: $quality)`.
    ///
    /// # Errors
    ///
    /// `NotSupportedException` for an unknown extension or a format the
    /// driver has no encoder of; `InvalidArgumentException` for a quality
    /// outside of 0 to 100; `EncoderException` when the encoding fails.
    fn encode_using_file_extension(&self, extension: &str, quality: i64)
    -> Result<Vec<u8>, Thrown>;
}

/// `class ImageManager`, on one driver.
#[derive(Debug, Clone)]
pub struct ImageManager {
    driver: Arc<dyn DriverInterface>,
}

impl ImageManager {
    /// `ImageManager::usingDriver($driver)` for a driver object.
    #[must_use]
    pub const fn using_driver(driver: Arc<dyn DriverInterface>) -> Self {
        Self { driver }
    }

    /// `ImageManager::usingDriver($driver)` for a class name:
    /// `new $driver()`, which checks that its PHP extension is loaded.
    ///
    /// # Errors
    ///
    /// intervention/image's exceptions: a class that does not exist (the
    /// vips driver is not installed), or the Imagick driver, whose
    /// extension the port does not have.
    pub fn using_driver_class(class: &str) -> Result<Self, Thrown> {
        let class = class.trim_start_matches('\\');
        if class.eq_ignore_ascii_case(GD_DRIVER) {
            return Ok(Self::using_driver(Arc::new(Gd)));
        }
        if class.eq_ignore_ascii_case(IMAGICK_DRIVER) {
            return Err(thrown(
                MISSING_DEPENDENCY_EXCEPTION,
                "Imagick PHP extension must be installed to use this driver",
            ));
        }
        Err(thrown(
            INVALID_ARGUMENT_EXCEPTION,
            "Argument $driver must be existing class name",
        ))
    }

    /// The manager's driver.
    #[must_use]
    pub fn driver(&self) -> &dyn DriverInterface {
        &*self.driver
    }

    /// `decodeBinary($binary)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty string, and the exception
    /// of the driver for data it cannot decode.
    pub fn decode_binary(&self, binary: &[u8]) -> Result<Box<dyn ImageInterface>, Thrown> {
        if binary.is_empty() {
            return Err(thrown(
                INVALID_ARGUMENT_EXCEPTION,
                "Unable to decode binary data from empty string",
            ));
        }
        self.driver.decode_binary(binary)
    }
}
