//! A stand-in for the part of intervention/image 4.4.3 that the package uses.
//!
//! `ImageManager::usingDriver()` with the GD driver,
//! `decodeBinary()`, and the image's `crop()`, `scaleDown()`,
//! `rotate()` and `encodeUsingFileExtension()`.
//!
//! intervention/image is a PHP library over PHP's GD extension (libgd).
//! The port does the same image work with the
//! [`image`](https://crates.io/crates/image) crate: it decodes and
//! encodes JPEG, PNG, GIF, WebP and BMP, and resizes. The crop, the
//! rotation and the size arithmetic follow intervention/image's GD
//! modifiers (`CropModifier`, `RotateModifier`, `Resizer::scaleDown()`);
//! the exceptions have intervention/image's classes and messages. The
//! pixels of a resized or freely rotated image can differ from libgd's
//! (see the crate README).
//!
//! Upstream: none

use std::io::Cursor;

use image::codecs::bmp::BmpEncoder;
use image::codecs::gif::GifEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Rgba, RgbaImage};
use php_value::Thrown;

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

/// `Intervention\Image\Exceptions\EncoderException`.
pub const ENCODER_EXCEPTION: &str = "Intervention\\Image\\Exceptions\\EncoderException";

/// `Config::$backgroundColor`'s default, `ffffff`.
const BACKGROUND: Rgba<u8> = Rgba([255, 255, 255, 255]);

/// An exception of intervention/image.
fn thrown(class: &str, message: impl Into<String>) -> Thrown {
    Thrown::new(class, message.into(), 0)
}

/// The image drivers the port has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Driver {
    /// `Intervention\Image\Drivers\Gd\Driver`.
    Gd,
}

impl Driver {
    /// `CanResolveDriver::resolveDriver($driver)` for a class name:
    /// `new $driver()`, which checks that its PHP extension is loaded.
    ///
    /// # Errors
    ///
    /// intervention/image's exceptions: a class that does not exist (the
    /// vips driver is not installed), or the Imagick driver, whose
    /// extension the port does not have.
    pub fn from_class(class: &str) -> Result<Self, Thrown> {
        let class = class.trim_start_matches('\\');
        if class.eq_ignore_ascii_case(GD_DRIVER) {
            return Ok(Self::Gd);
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

    /// `id()`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Gd => "GD",
        }
    }
}

/// `class ImageManager`, on one driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageManager {
    driver: Driver,
}

impl ImageManager {
    /// `ImageManager::usingDriver($driver)`.
    #[must_use]
    pub const fn using_driver(driver: Driver) -> Self {
        Self { driver }
    }

    /// The manager's driver.
    #[must_use]
    pub const fn driver(self) -> Driver {
        self.driver
    }

    /// `decodeBinary($binary)`: GD's `BinaryImageDecoder`, which turns
    /// a JPEG by its EXIF orientation (`Config::$autoOrientation`). An
    /// animated GIF keeps its first frame.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty string,
    /// `ImageDecoderException` for data GD cannot decode.
    pub fn decode_binary(self, binary: &[u8]) -> Result<Image, Thrown> {
        if binary.is_empty() {
            return Err(thrown(
                INVALID_ARGUMENT_EXCEPTION,
                "Unable to decode binary data from empty string",
            ));
        }
        let unsupported = || {
            thrown(
                IMAGE_DECODER_EXCEPTION,
                "Failed to decode unsupported image format from binary data",
            )
        };
        let reader = ImageReader::new(Cursor::new(binary))
            .with_guessed_format()
            .map_err(|_| unsupported())?;
        let format = reader.format();
        // imagecreatefromstring(): the formats of PHP's bundled libgd.
        if !matches!(
            format,
            Some(
                ImageFormat::Jpeg
                    | ImageFormat::Png
                    | ImageFormat::Gif
                    | ImageFormat::WebP
                    | ImageFormat::Bmp
            )
        ) {
            return Err(unsupported());
        }
        let mut decoder = reader.into_decoder().map_err(|_| unsupported())?;
        let orientation = decoder.orientation().ok();
        let mut image = DynamicImage::from_decoder(decoder).map_err(|_| unsupported())?;
        // The EXIF data is read for JPEG (and TIFF, which GD does not decode).
        if format == Some(ImageFormat::Jpeg)
            && let Some(orientation) = orientation
        {
            image.apply_orientation(orientation);
        }
        Ok(Image {
            driver: self.driver,
            pixels: image.into_rgba8(),
        })
    }
}

/// `class Image`: one frame of true-colour pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    driver: Driver,
    pixels: RgbaImage,
}

/// A size in pixels, as a PHP int.
fn int(size: u32) -> i64 {
    i64::from(size)
}

/// A PHP int as a size in pixels (at least 1, as `Size` refuses 0).
fn size(value: i64) -> u32 {
    u32::try_from(value.max(1)).unwrap_or(u32::MAX)
}

/// A coordinate inside an image, as a pixel index.
fn index(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

impl Image {
    /// A new image of these pixels, on `driver`.
    #[must_use]
    pub const fn new(driver: Driver, pixels: RgbaImage) -> Self {
        Self { driver, pixels }
    }

    /// `width()`.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.pixels.width()
    }

    /// `height()`.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.pixels.height()
    }

    /// The image's pixels.
    #[must_use]
    pub const fn pixels(&self) -> &RgbaImage {
        &self.pixels
    }

    /// `crop($width, $height, $x, $y)`: GD's `CropModifier` with the
    /// default `top-left` alignment. The areas outside of the image get
    /// the configured background colour (white).
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a width or height below 1.
    pub fn crop(&mut self, width: i64, height: i64, x: i64, y: i64) -> Result<(), Thrown> {
        if width < 1 || height < 1 {
            return Err(thrown(
                INVALID_ARGUMENT_EXCEPTION,
                format!("Invalid target size {width}x{height}"),
            ));
        }
        let (original_width, original_height) = (int(self.width()), int(self.height()));
        let mut modified = RgbaImage::from_pixel(size(width), size(height), BACKGROUND);

        // define target width & height
        let mut target_width = width.min(original_width);
        let mut target_height = height.min(original_height);
        if target_width < original_width {
            target_width += x;
        }
        if target_height < original_height {
            target_height += y;
        }

        // imagecopyresampled() at the same size, without alpha blending: a
        // copy of the source's (0, 0, $targetWidth, $targetHeight) to
        // (-$x, -$y), clipped to both images.
        for source_y in 0..target_height.min(original_height) {
            for source_x in 0..target_width.min(original_width) {
                let (target_x, target_y) = (source_x - x, source_y - y);
                if (0..width).contains(&target_x) && (0..height).contains(&target_y) {
                    let pixel = *self.pixels.get_pixel(index(source_x), index(source_y));
                    modified.put_pixel(index(target_x), index(target_y), pixel);
                }
            }
        }
        self.pixels = modified;
        Ok(())
    }

    /// `scaleDown($width, $height)`: resizes to fit in the size,
    /// keeping the aspect ratio, never larger than the image.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a width or height below 1.
    pub fn scale_down(&mut self, width: i64, height: i64) -> Result<(), Thrown> {
        if width < 1 || height < 1 {
            return Err(thrown(
                INVALID_ARGUMENT_EXCEPTION,
                format!("Invalid target size {width}x{height}"),
            ));
        }
        let (original_width, original_height) = (int(self.width()), int(self.height()));
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP divides the sizes as floats"
        )]
        let aspect_ratio = original_width as f64 / original_height as f64;
        // Resizer::proportionalWidth() and proportionalHeight()
        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            reason = "PHP's (int) round() of a float"
        )]
        let (proportional_width, proportional_height) = (
            1.max((height as f64 * aspect_ratio).round() as i64),
            1.max((width as f64 / aspect_ratio).round() as i64),
        );
        let new_width = proportional_width.min(width).min(original_width);
        let new_height = proportional_height.min(height).min(original_height);
        if (new_width, new_height) != (original_width, original_height) {
            self.pixels = imageops::resize(
                &self.pixels,
                size(new_width),
                size(new_height),
                FilterType::Triangle,
            );
        }
        Ok(())
    }

    /// `rotate($angle)`: GD's `RotateModifier`, which turns clockwise by
    /// `fmod($angle, 360)` degrees (`imagerotate()` of the negated
    /// angle). A turn by a multiple of 90 degrees moves the pixels; any
    /// other angle makes the image as large as the turned rectangle,
    /// with the background colour (white) in the new areas.
    pub fn rotate(&mut self, angle: f64) {
        let angle = angle % 360.0;
        if angle == 0.0 {
            return;
        }
        let clockwise = if angle < 0.0 { angle + 360.0 } else { angle };
        self.pixels = if (clockwise - 90.0).abs() < f64::EPSILON {
            imageops::rotate90(&self.pixels)
        } else if (clockwise - 180.0).abs() < f64::EPSILON {
            imageops::rotate180(&self.pixels)
        } else if (clockwise - 270.0).abs() < f64::EPSILON {
            imageops::rotate270(&self.pixels)
        } else {
            rotate_free(&self.pixels, clockwise)
        };
    }

    /// `encodeUsingFileExtension($extension, quality: $quality)`: the
    /// encoded data, by `FileExtensionEncoder` and the GD driver's
    /// encoder of the extension's format.
    ///
    /// # Errors
    ///
    /// `NotSupportedException` for an unknown extension or a format the
    /// driver has no encoder of; `InvalidArgumentException` for a JPEG
    /// or WebP quality outside of 0 to 100; `EncoderException` when the
    /// encoding fails.
    pub fn encode_using_file_extension(
        &self,
        extension: &str,
        quality: i64,
    ) -> Result<Vec<u8>, Thrown> {
        if extension.is_empty() {
            return Err(thrown(
                INVALID_ARGUMENT_EXCEPTION,
                "Unable to find file extension from empty string",
            ));
        }
        let format = Format::from_extension(&extension.to_ascii_lowercase()).ok_or_else(|| {
            thrown(
                NOT_SUPPORTED_EXCEPTION,
                format!("Unable to find encoder for unknown file extension \"{extension}\""),
            )
        })?;
        // Format::encoder(): only JPEG, WebP and AVIF take a quality.
        if matches!(format, Format::Jpeg | Format::Webp | Format::Avif)
            && !(0..=100).contains(&quality)
        {
            return Err(thrown(
                INVALID_ARGUMENT_EXCEPTION,
                "Quality must be in range 0 to 100",
            ));
        }
        let failed = |_| thrown(ENCODER_EXCEPTION, "Failed to encode image");
        let mut out = Vec::new();
        match format {
            Format::Jpeg => {
                // Cloner::cloneBlended(): JPEG has no alpha channel.
                let blended = blend(&self.pixels, BACKGROUND);
                let quality = u8::try_from(quality.max(1)).unwrap_or(100);
                JpegEncoder::new_with_quality(&mut out, quality)
                    .encode_image(&blended)
                    .map_err(failed)?;
            }
            Format::Png => self
                .pixels
                .write_with_encoder(PngEncoder::new(&mut out))
                .map_err(failed)?,
            Format::Gif => GifEncoder::new(&mut out)
                .encode(
                    self.pixels.as_raw(),
                    self.width(),
                    self.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(failed)?,
            Format::Bmp => DynamicImage::ImageRgba8(self.pixels.clone())
                .into_rgb8()
                .write_with_encoder(BmpEncoder::new(&mut out))
                .map_err(failed)?,
            Format::Webp => self
                .pixels
                .write_with_encoder(WebPEncoder::new_lossless(&mut out))
                .map_err(failed)?,
            Format::Avif | Format::Other(_) => {
                return Err(thrown(
                    NOT_SUPPORTED_EXCEPTION,
                    format!(
                        "Class '{}' is not supported by {} driver",
                        format.encoder(),
                        self.driver.id()
                    ),
                ));
            }
        }
        Ok(out)
    }
}

/// The image formats of `FileExtension`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Jpeg,
    Png,
    Gif,
    Bmp,
    Webp,
    Avif,
    /// A format the GD driver has no encoder of, by its encoder's short
    /// class name.
    Other(&'static str),
}

impl Format {
    /// `FileExtension::from($extension)->format()`.
    fn from_extension(extension: &str) -> Option<Self> {
        Some(match extension {
            "jpg" | "jpeg" | "pjpg" | "pjpeg" => Self::Jpeg,
            "webp" => Self::Webp,
            "avif" => Self::Avif,
            "bmp" => Self::Bmp,
            "gif" => Self::Gif,
            "png" => Self::Png,
            "tif" | "tiff" => Self::Other("TiffEncoder"),
            "jp2" | "j2k" | "jp2k" | "jpf" | "jpm" | "jpg2" | "j2c" | "jpc" | "jpx" => {
                Self::Other("Jpeg2000Encoder")
            }
            "heic" | "heif" => Self::Other("HeicEncoder"),
            "jxl" => Self::Other("JxlEncoder"),
            "ico" => Self::Other("IcoEncoder"),
            _ => return None,
        })
    }

    /// The short class name of the format's encoder.
    const fn encoder(self) -> &'static str {
        match self {
            Self::Jpeg => "JpegEncoder",
            Self::Png => "PngEncoder",
            Self::Gif => "GifEncoder",
            Self::Bmp => "BmpEncoder",
            Self::Webp => "WebpEncoder",
            Self::Avif => "AvifEncoder",
            Self::Other(encoder) => encoder,
        }
    }
}

/// The image over an opaque `background`.
fn blend(pixels: &RgbaImage, background: Rgba<u8>) -> image::RgbImage {
    image::RgbImage::from_fn(pixels.width(), pixels.height(), |x, y| {
        let Rgba([r, g, b, a]) = *pixels.get_pixel(x, y);
        let mix = |front: u8, back: u8| {
            let (front, back, a) = (u32::from(front), u32::from(back), u32::from(a));
            u8::try_from((front * a + back * (255 - a) + 127) / 255).unwrap_or(u8::MAX)
        };
        image::Rgb([
            mix(r, background[0]),
            mix(g, background[1]),
            mix(b, background[2]),
        ])
    })
}

/// A clockwise turn by `degrees` (not a multiple of 90): the image as
/// large as the turned rectangle, bilinear, with the background colour
/// outside of the source.
fn rotate_free(source: &RgbaImage, degrees: f64) -> RgbaImage {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (width, height) = (f64::from(source.width()), f64::from(source.height()));
    let new_width = height
        .mul_add(sin.abs(), width * cos.abs())
        .round()
        .max(1.0);
    let new_height = height
        .mul_add(cos.abs(), width * sin.abs())
        .round()
        .max(1.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "sizes rounded and at least 1"
    )]
    let mut out = RgbaImage::from_pixel(new_width as u32, new_height as u32, BACKGROUND);
    let (center_x, center_y) = (width / 2.0, height / 2.0);
    let (new_center_x, new_center_y) = (new_width / 2.0, new_height / 2.0);
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        // The source point of the target pixel's centre: the inverse turn.
        let dx = f64::from(x) + 0.5 - new_center_x;
        let dy = f64::from(y) + 0.5 - new_center_y;
        let source_x = dy.mul_add(sin, dx * cos) + center_x - 0.5;
        let source_y = dy.mul_add(cos, -dx * sin) + center_y - 0.5;
        if let Some(sampled) = bilinear(source, source_x, source_y) {
            *pixel = sampled;
        }
    }
    out
}

/// The bilinear sample of `source` at (`x`, `y`), or `None` outside of
/// it.
fn bilinear(source: &RgbaImage, x: f64, y: f64) -> Option<Rgba<u8>> {
    let (width, height) = (f64::from(source.width()), f64::from(source.height()));
    if x < -0.5 || y < -0.5 || x > width - 0.5 || y > height - 0.5 {
        return None;
    }
    let x = x.clamp(0.0, width - 1.0);
    let y = y.clamp(0.0, height - 1.0);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "coordinates clamped into the image"
    )]
    let (x0, y0) = (x0 as u32, y0 as u32);
    let x1 = (x0 + 1).min(source.width() - 1);
    let y1 = (y0 + 1).min(source.height() - 1);
    let (p00, p10) = (source.get_pixel(x0, y0), source.get_pixel(x1, y0));
    let (p01, p11) = (source.get_pixel(x0, y1), source.get_pixel(x1, y1));
    let mut out = [0_u8; 4];
    for (channel, value) in out.iter_mut().enumerate() {
        let top = f64::from(p10[channel]).mul_add(fx, f64::from(p00[channel]) * (1.0 - fx));
        let bottom = f64::from(p11[channel]).mul_add(fx, f64::from(p01[channel]) * (1.0 - fx));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a channel value in 0..=255"
        )]
        {
            *value = bottom
                .mul_add(fy, top * (1.0 - fy))
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
    Some(Rgba(out))
}
