//! GIF images with all their frames, as intervention/gif 5.0.5 splits and
//! builds them, on the [`gif`](https://crates.io/crates/gif) crate.
//!
//! Upstream: none

use std::borrow::Cow;

use ::gif::{ColorOutput, DecodeOptions, DisposalMethod, Encoder, Repeat};
use image::{Rgba, RgbaImage};
use php_value::Thrown;

use super::encoder::failed;
use super::{Frame, Image};
use crate::intervention::image_manager::{IMAGE_DECODER_EXCEPTION, thrown};

/// A pixel of `Splitter::createTransparentCanvas()`.
const TRANSPARENT: Rgba<u8> = Rgba([0, 0, 0, 0]);

/// `NativeObjectDecoder::decodeGif()`.
pub(super) fn decode(binary: &[u8]) -> Result<Image, Thrown> {
    let invalid = || thrown(IMAGE_DECODER_EXCEPTION, "Failed to decode GIF format");
    split(binary).ok().flatten().ok_or_else(invalid)
}

/// `Splitter::split()` and `flatten()`: each frame as the whole image that
/// shows at its time. `None` without a frame.
fn split(binary: &[u8]) -> Result<Option<Image>, ::gif::DecodingError> {
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    let mut decoder = options.read_info(binary)?;
    let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));

    let mut base = RgbaImage::from_pixel(width, height, TRANSPARENT);
    let mut frames = Vec::new();
    let mut whole = false;
    while let Some(frame) = decoder.read_next_frame()? {
        whole = (u32::from(frame.width), u32::from(frame.height)) == (width, height);
        let mut canvas = base.clone();
        draw(&mut canvas, frame);
        frames.push(Frame {
            pixels: canvas.clone(),
            delay: f64::from(frame.delay) / 100.0,
            has_transparent_colour: true,
        });
        // The disposal method says what the next frame is drawn on.
        match frame.dispose {
            DisposalMethod::Previous => {}
            DisposalMethod::Background => {
                clear(&mut canvas, frame);
                base = canvas;
            }
            DisposalMethod::Any | DisposalMethod::Keep => base = canvas,
        }
    }
    // flatten() does not change one frame that covers the whole image.
    if let [frame] = &mut frames[..]
        && whole
    {
        frame.has_transparent_colour = false;
    }
    // The format has the number of repetitions after the first run.
    let loops = match decoder.repeat() {
        Repeat::Infinite => 0,
        Repeat::Finite(repetitions) => u32::from(repetitions) + 1,
    };
    Ok(Image::new(frames, loops))
}

/// The pixels of the image that a frame covers.
fn area<'a>(
    canvas: &'a mut RgbaImage,
    frame: &::gif::Frame<'_>,
) -> impl Iterator<Item = (u32, u32, &'a mut Rgba<u8>)> {
    let (left, top) = (u32::from(frame.left), u32::from(frame.top));
    let (width, height) = (u32::from(frame.width), u32::from(frame.height));
    canvas
        .enumerate_pixels_mut()
        .filter_map(move |(x, y, pixel)| {
            let (x, y) = (x.checked_sub(left)?, y.checked_sub(top)?);
            (x < width && y < height).then_some((x, y, pixel))
        })
}

/// Draws a frame, whose transparent pixels keep what is there.
fn draw(canvas: &mut RgbaImage, frame: &::gif::Frame<'_>) {
    let row = usize::from(frame.width);
    let (pixels, _) = frame.buffer.as_chunks::<4>();
    for (x, y, pixel) in area(canvas, frame) {
        let source = pixels.get(y as usize * row + x as usize);
        if let Some(source) = source.filter(|source| source[3] != 0) {
            *pixel = Rgba(*source);
        }
    }
}

/// Makes the area of a frame transparent.
fn clear(canvas: &mut RgbaImage, frame: &::gif::Frame<'_>) {
    for (_, _, pixel) in area(canvas, frame) {
        *pixel = TRANSPARENT;
    }
}

/// `GifEncoder`: `imagegif()` of each frame, and `Builder` for an
/// animation.
pub(super) fn encode(image: &Image) -> Result<Vec<u8>, Thrown> {
    let side = |length: u32| u16::try_from(length).map_err(|_| failed());
    let canvas = (
        side(image.pixels().width())?,
        side(image.pixels().height())?,
    );
    write(image, canvas).map_err(|_| failed())
}

fn write(image: &Image, (width, height): (u16, u16)) -> Result<Vec<u8>, ::gif::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, width, height, &[])?;
    // Builder::setLoops(): an animation that runs once has no extension.
    if image.frames().len() > 1 {
        match image.loops().checked_sub(1) {
            None => encoder.set_repeat(Repeat::Infinite)?,
            Some(0) => {}
            Some(repetitions) => {
                let repetitions = u16::try_from(repetitions).unwrap_or(u16::MAX);
                encoder.set_repeat(Repeat::Finite(repetitions))?;
            }
        }
    }
    for frame in image.frames() {
        let mut native = native(frame, (width, height));
        // Only a frame of an animation has a delay.
        if image.frames().len() == 1 {
            native.delay = 0;
            native.dispose = DisposalMethod::Any;
        }
        encoder.write_frame(&native)?;
    }
    drop(encoder);
    Ok(out)
}

/// A frame with at most 256 colours, of which one can be transparent.
fn native(frame: &Frame, (width, height): (u16, u16)) -> ::gif::Frame<'static> {
    let mut pixels = frame.pixels.clone().into_raw();
    let mut native = ::gif::Frame::from_rgba_speed(width, height, &mut pixels, 1);
    native.buffer = Cow::Owned(native.buffer.into_owned());
    native.dispose = DisposalMethod::Background;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "PHP's intval() of a delay that came from 16 bits"
    )]
    {
        native.delay = (frame.delay * 100.0) as u16;
    }
    native
}
