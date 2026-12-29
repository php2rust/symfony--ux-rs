//! The encoders of the GD driver.
//!
//! Upstream: none

use image::codecs::bmp::BmpEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ImageResult, Rgba, RgbaImage};
use php_value::Thrown;

use super::{BACKGROUND, Image, gif};
use crate::intervention::image_manager::{
    ENCODER_EXCEPTION, INVALID_ARGUMENT_EXCEPTION, NOT_SUPPORTED_EXCEPTION, thrown,
};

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

/// `encodeUsingFileExtension()`: by `FileExtensionEncoder` and the driver's
/// encoder of the extension's format. Only a GIF has more than one frame.
pub(super) fn encode(image: &Image, extension: &str, quality: i64) -> Result<Vec<u8>, Thrown> {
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
    let takes_quality = matches!(format, Format::Jpeg | Format::Webp | Format::Avif);
    let quality = match u8::try_from(quality) {
        Ok(quality @ 0..=100) => quality,
        _ if takes_quality => {
            return Err(thrown(
                INVALID_ARGUMENT_EXCEPTION,
                "Quality must be in range 0 to 100",
            ));
        }
        _ => 0,
    };
    let pixels = image.pixels();
    match format {
        Format::Jpeg => jpeg(pixels, quality),
        Format::Png => written(|out| pixels.write_with_encoder(PngEncoder::new(out))),
        Format::Gif => gif::encode(image),
        Format::Bmp => {
            let opaque = DynamicImage::ImageRgba8(pixels.clone()).into_rgb8();
            written(|out| opaque.write_with_encoder(BmpEncoder::new(out)))
        }
        Format::Webp => webp(pixels, quality),
        #[cfg(feature = "avif")]
        Format::Avif => avif(pixels, quality),
        #[cfg(not(feature = "avif"))]
        Format::Avif => Err(not_supported(format)),
        Format::Other(_) => Err(not_supported(format)),
    }
}

/// The exception for a format the driver has no encoder of.
fn not_supported(format: Format) -> Thrown {
    thrown(
        NOT_SUPPORTED_EXCEPTION,
        format!("Class '{}' is not supported by GD driver", format.encoder()),
    )
}

/// The exception for an encoder that failed.
pub(super) fn failed() -> Thrown {
    thrown(ENCODER_EXCEPTION, "Failed to encode image")
}

/// The bytes that an encoder writes.
fn written(encode: impl FnOnce(&mut Vec<u8>) -> ImageResult<()>) -> Result<Vec<u8>, Thrown> {
    let mut out = Vec::new();
    encode(&mut out).map_err(|_| failed())?;
    Ok(out)
}

/// `JpegEncoder`: `Cloner::cloneBlended()`, as JPEG has no alpha channel.
fn jpeg(pixels: &RgbaImage, quality: u8) -> Result<Vec<u8>, Thrown> {
    let blended = blend(pixels, BACKGROUND);
    written(|out| JpegEncoder::new_with_quality(out, quality.max(1)).encode_image(&blended))
}

/// `WebpEncoder`: `imagewebp()` of libwebp. The quality 100 is without
/// loss (`IMG_WEBP_LOSSLESS`).
#[cfg(feature = "webp-lossy")]
fn webp(pixels: &RgbaImage, quality: u8) -> Result<Vec<u8>, Thrown> {
    ::webp::Encoder::from_rgba(pixels, pixels.width(), pixels.height())
        .encode_simple(quality == 100, f32::from(quality))
        .map(|encoded| encoded.to_vec())
        .map_err(|_| failed())
}

/// `WebpEncoder` without libwebp: always without loss.
#[cfg(not(feature = "webp-lossy"))]
fn webp(pixels: &RgbaImage, _quality: u8) -> Result<Vec<u8>, Thrown> {
    use image::codecs::webp::WebPEncoder;

    written(|out| pixels.write_with_encoder(WebPEncoder::new_lossless(out)))
}

/// `AvifEncoder`: `imageavif()`, whose default speed is 6.
#[cfg(feature = "avif")]
fn avif(pixels: &RgbaImage, quality: u8) -> Result<Vec<u8>, Thrown> {
    use image::codecs::avif::AvifEncoder;

    written(|out| {
        let encoder = AvifEncoder::new_with_speed_quality(out, 6, quality.max(1));
        pixels.write_with_encoder(encoder)
    })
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
