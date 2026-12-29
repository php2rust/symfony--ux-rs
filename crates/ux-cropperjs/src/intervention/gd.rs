//! The GD driver of the stand-in for intervention/image
//! ([`super::image_manager`]).
//!
//! intervention/image is a PHP library over PHP's GD extension (libgd).
//! The port does the same image work with the
//! [`image`](https://crates.io/crates/image) crate, which decodes and
//! encodes JPEG, PNG, WebP and BMP, and resizes. [`gif`] has the frames of
//! GIF images, and [`encoder`] the output formats. The crop, the rotation
//! and the size arithmetic follow intervention/image's GD modifiers
//! (`CropModifier`, `RotateModifier`, `Resizer::scaleDown()`). The pixels
//! of a resized or freely rotated image can differ from libgd's (see the
//! crate README).
//!
//! Upstream: none

mod encoder;
mod gif;

use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Rgba, RgbaImage, imageops};
use php_value::Thrown;

use super::image_manager::{
    DriverInterface, GD_DRIVER, IMAGE_DECODER_EXCEPTION, INVALID_ARGUMENT_EXCEPTION,
    ImageInterface, MODIFIER_EXCEPTION, thrown,
};

/// `Config::$backgroundColor`'s default, `ffffff`.
const BACKGROUND: Rgba<u8> = Rgba([255, 255, 255, 255]);

/// `Intervention\Image\Drivers\Gd\Driver`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gd;

impl DriverInterface for Gd {
    fn class(&self) -> &str {
        GD_DRIVER
    }

    /// GD's `BinaryImageDecoder`, which keeps all frames of a GIF and turns
    /// a JPEG by its EXIF orientation (`Config::$autoOrientation`).
    fn decode_binary(&self, binary: &[u8]) -> Result<Box<dyn ImageInterface>, Thrown> {
        Ok(Box::new(Image::decode(binary)?))
    }
}

/// `class Image`: the frames of an image, in true colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    frames: Vec<Frame>,
    /// `loops()`: how many times an animation runs, 0 for no end.
    loops: u32,
}

/// `class Frame`.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The pixels of the whole image at this time.
    pub pixels: RgbaImage,
    /// `delay()`, in seconds.
    pub delay: f64,
    /// `imagecolortransparent()`: whether GD has a transparent colour for
    /// the image. A free turn mixes such pixels as transparent white.
    pub has_transparent_colour: bool,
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
    /// A new image of these frames. The first frame is the image where a
    /// format has only one.
    ///
    /// Returns `None` without a frame.
    #[must_use]
    pub fn new(frames: Vec<Frame>, loops: u32) -> Option<Self> {
        (!frames.is_empty()).then_some(Self { frames, loops })
    }

    /// The frames.
    #[must_use]
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    /// `loops()`.
    #[must_use]
    pub const fn loops(&self) -> u32 {
        self.loops
    }

    /// `core()->native()`: the pixels of the first frame.
    #[must_use]
    pub fn pixels(&self) -> &RgbaImage {
        &self.frames[0].pixels
    }

    /// Decodes an image.
    ///
    /// # Errors
    ///
    /// `ImageDecoderException` for data GD cannot decode.
    pub fn decode(binary: &[u8]) -> Result<Self, Thrown> {
        if binary.starts_with(b"GIF87a") || binary.starts_with(b"GIF89a") {
            return gif::decode(binary);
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
            Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP | ImageFormat::Bmp)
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
        let mut pixels = image.into_rgba8();
        for pixel in pixels.pixels_mut() {
            pixel[3] = opacity(transparency(pixel[3]));
        }
        Ok(Self {
            frames: vec![Frame {
                pixels,
                delay: 0.0,
                has_transparent_colour: false,
            }],
            loops: 0,
        })
    }
}

impl ImageInterface for Image {
    fn width(&self) -> u32 {
        self.pixels().width()
    }

    fn height(&self) -> u32 {
        self.pixels().height()
    }

    /// `CropModifier` with the default `top-left` alignment. The new areas
    /// are white.
    fn crop(&mut self, width: i64, height: i64, x: i64, y: i64) -> Result<(), Thrown> {
        check_size(width, height)?;
        for frame in &mut self.frames {
            frame.pixels = crop(&frame.pixels, (width, height), (x, y));
            frame.has_transparent_colour = false;
        }
        Ok(())
    }

    fn scale_down(&mut self, width: i64, height: i64) -> Result<(), Thrown> {
        check_size(width, height)?;
        let original = (self.width(), self.height());
        let new = scaled_size((int(original.0), int(original.1)), (width, height));
        if new != original {
            for frame in &mut self.frames {
                frame.pixels = resize(&frame.pixels, new);
                frame.has_transparent_colour = true;
            }
        }
        Ok(())
    }

    /// `RotateModifier`, which turns clockwise by `fmod($angle, 360)`
    /// degrees (`imagerotate()` of the negated angle). A turn by a multiple
    /// of 90 degrees moves the pixels; any other angle makes the image as
    /// large as the turned rectangle, with white in the new areas.
    fn rotate(&mut self, angle: f64) -> Result<(), Thrown> {
        let angle = angle % 360.0;
        if angle != 0.0 {
            let clockwise = if angle < 0.0 { angle + 360.0 } else { angle };
            for frame in &mut self.frames {
                if frame.has_transparent_colour {
                    for pixel in frame.pixels.pixels_mut().filter(|pixel| pixel[3] == 0) {
                        *pixel = Rgba([255, 255, 255, 0]);
                    }
                    frame.has_transparent_colour = false;
                }
                frame.pixels = rotate(&frame.pixels, clockwise).ok_or_else(|| {
                    thrown(
                        MODIFIER_EXCEPTION,
                        "Failed to apply Intervention\\Image\\Drivers\\Gd\\Modifiers\\RotateModifier, unable to rotate image",
                    )
                })?;
            }
        }
        Ok(())
    }

    fn encode_using_file_extension(
        &self,
        extension: &str,
        quality: i64,
    ) -> Result<Vec<u8>, Thrown> {
        encoder::encode(self, extension, quality)
    }
}

/// `new Size($width, $height)`.
fn check_size(width: i64, height: i64) -> Result<(), Thrown> {
    if width < 1 || height < 1 {
        return Err(thrown(
            INVALID_ARGUMENT_EXCEPTION,
            format!("Invalid target size {width}x{height}"),
        ));
    }
    Ok(())
}

/// `CropModifier::cropFrame()`.
fn crop(source: &RgbaImage, (width, height): (i64, i64), (x, y): (i64, i64)) -> RgbaImage {
    let (original_width, original_height) = (int(source.width()), int(source.height()));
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
                let pixel = *source.get_pixel(index(source_x), index(source_y));
                modified.put_pixel(index(target_x), index(target_y), pixel);
            }
        }
    }
    modified
}

/// `Resizer::scaleDown()`: the size of an image that is scaled to fit in
/// `(width, height)`.
fn scaled_size(
    (original_width, original_height): (i64, i64),
    (width, height): (i64, i64),
) -> (u32, u32) {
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
    (size(new_width), size(new_height))
}

/// `imagecopyresampled()` to a smaller size: each pixel is the mean of the
/// area that it covers. A pixel counts by its opacity, so a transparent
/// pixel does not give its colour to the ones near it.
fn resize(source: &RgbaImage, (width, height): (u32, u32)) -> RgbaImage {
    let columns = coverage(source.width(), width);
    let rows = coverage(source.height(), height);
    RgbaImage::from_fn(width, height, |x, y| {
        let (mut colour, mut opacity, mut area) = ([0.0; 3], 0.0, 0.0);
        for &(source_y, part_y) in &rows[y as usize] {
            for &(source_x, part_x) in &columns[x as usize] {
                let [r, g, b, a] = source.get_pixel(source_x, source_y).0.map(f64::from);
                let part = part_x * part_y;
                area += part;
                opacity = a.mul_add(part, opacity);
                for (sum, value) in colour.iter_mut().zip([r, g, b]) {
                    *sum = (value * a).mul_add(part, *sum);
                }
            }
        }
        if opacity == 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let [r, g, b] = colour.map(|sum| sum / opacity);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a channel value in 0..=255"
        )]
        Rgba([r, g, b, opacity / area].map(|value| value.round().clamp(0.0, 255.0) as u8))
    })
}

/// For each of `target` pixels in a line, the pixels of the `source` ones
/// that it covers, and how much of each.
fn coverage(source: u32, target: u32) -> Vec<Vec<(u32, f64)>> {
    let scale = f64::from(source) / f64::from(target);
    let line = (0..target).map(|x| {
        let (start, end) = (f64::from(x) * scale, f64::from(x + 1) * scale);
        let covered = (0..source).filter_map(|pixel| {
            let part = end.min(f64::from(pixel + 1)) - start.max(f64::from(pixel));
            (part > 1e-9).then_some((pixel, part))
        });
        covered.collect()
    });
    line.collect()
}

/// `RotateModifier::modifyFrame()` for an angle from 0 to 360 degrees.
fn rotate(source: &RgbaImage, clockwise: f64) -> Option<RgbaImage> {
    if (clockwise - 90.0).abs() < f64::EPSILON {
        Some(imageops::rotate90(source))
    } else if (clockwise - 180.0).abs() < f64::EPSILON {
        Some(imageops::rotate180(source))
    } else if (clockwise - 270.0).abs() < f64::EPSILON {
        Some(imageops::rotate270(source))
    } else {
        rotate_free(source, clockwise)
    }
}

/// A clockwise turn by `degrees` (not a multiple of 90): the image as
/// large as the turned rectangle, bilinear, with the background colour
/// outside of the source. `None` where `imagerotate()` fails: an image
/// without a pixel.
fn rotate_free(source: &RgbaImage, degrees: f64) -> Option<RgbaImage> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (width, height) = (f64::from(source.width()), f64::from(source.height()));
    // The sizes that imagerotate() gives: the width is one pixel smaller
    // than the turned rectangle.
    let new_width = height.mul_add(sin.abs(), width * cos.abs()).floor() - 1.0;
    let new_height = height.mul_add(cos.abs(), width * sin.abs()).floor();
    if new_width < 1.0 || new_height < 1.0 {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "whole sizes of at least 1"
    )]
    let mut out = RgbaImage::from_pixel(new_width as u32, new_height as u32, BACKGROUND);
    // The middle of both images, in whole pixels.
    let middle = |length: u32| f64::from(length / 2);
    let (center_x, center_y) = (middle(source.width()), middle(source.height()));
    let (new_center_x, new_center_y) = (middle(out.width()), middle(out.height()));
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        // The source point of the target pixel: the inverse turn.
        let dx = f64::from(x) - new_center_x;
        let dy = f64::from(y) - new_center_y;
        let source_x = dy.mul_add(sin, dx * cos) + center_x + 0.5;
        let source_y = dy.mul_add(cos, -dx * sin) + center_y + 0.5;
        // libgd reads one pixel to the right of and below that point. Thus
        // the first row and the first column do not show.
        if (0.0..width - 1.0).contains(&source_x) && (0.0..height - 1.0).contains(&source_y) {
            *pixel = bilinear(source, source_x + 1.0, source_y + 1.0);
        }
    }
    Some(out)
}

/// The bilinear sample of `source` at (`x`, `y`), which are at least 0,
/// with the precision of libgd: 8 bits for each weight, rounded down.
fn bilinear(source: &RgbaImage, x: f64, y: f64) -> Rgba<u8> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a point in the image"
    )]
    let fixed = |value: f64| (value * 256.0) as u32;
    let (x, y) = (fixed(x), fixed(y));
    let (right, down) = (x % 256, y % 256);
    let sample =
        |x: u32, y: u32| source.get_pixel(x.min(source.width() - 1), y.min(source.height() - 1));
    let (x, y) = (x / 256, y / 256);
    let parts = [
        (sample(x, y), (256 - right) * (256 - down) / 256),
        (sample(x + 1, y), right * (256 - down) / 256),
        (sample(x, y + 1), (256 - right) * down / 256),
        (sample(x + 1, y + 1), right * down / 256),
    ];
    let mix = |channel: &dyn Fn(&Rgba<u8>) -> u8| {
        let sum: u32 = parts
            .iter()
            .map(|(pixel, weight)| u32::from(channel(pixel)) * weight)
            .sum();
        u8::try_from(sum / 256).unwrap_or(u8::MAX)
    };
    Rgba([
        mix(&|pixel| pixel[0]),
        mix(&|pixel| pixel[1]),
        mix(&|pixel| pixel[2]),
        opacity(mix(&|pixel| transparency(pixel[3]))),
    ])
}

/// The transparency that GD keeps for an opacity: 7 bits.
const fn transparency(opacity: u8) -> u8 {
    (u8::MAX - opacity) >> 1
}

/// The opacity of a transparency of GD, from 0 to 127.
const fn opacity(transparency: u8) -> u8 {
    u8::MAX - ((transparency << 1) + (transparency >> 6))
}
