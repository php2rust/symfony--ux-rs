//! What a crop makes of animated GIF, WebP and AVIF images, as
//! `oracle/recorders/cropperjs_images.php` recorded it with PHP's GD.
//!
//! Upstream: none

use std::collections::HashMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

use flate2::read::ZlibDecoder;
use image::RgbImage;
use image::codecs::png::PngEncoder;
use php_value::{Thrown, base64};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_ux_cropperjs::intervention::gd::Image;
use symfony_ux_cropperjs::intervention::image_manager::{
    GD_DRIVER, ImageManager, MODIFIER_EXCEPTION,
};
use symfony_ux_cropperjs::model::crop::Crop;

fn recording() -> Json {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/images.json");
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

/// The recorded frames: size, delay and pixels.
fn frames(image: &Json) -> Vec<((u32, u32), f64, Vec<u8>)> {
    let side = |value: &Json| u32::try_from(value.as_u64().unwrap()).unwrap();
    let frames = image["frames"].as_array().unwrap().iter().map(|frame| {
        let compressed = base64::decode(frame[3].as_str().unwrap().as_bytes());
        let mut pixels = Vec::new();
        ZlibDecoder::new(&compressed[..])
            .read_to_end(&mut pixels)
            .unwrap();
        let dimensions = (side(&frame[0]), side(&frame[1]));
        (dimensions, frame[2].as_f64().unwrap(), pixels)
    });
    frames.collect()
}

/// The largest and the mean difference of two pixels in a channel. The
/// colour of a transparent pixel does not count.
fn difference(expected: &[u8], actual: &[u8]) -> (u8, f64) {
    assert_eq!(expected.len(), actual.len());
    let (mut largest, mut sum) = (0, 0.0);
    for (expected, actual) in expected.chunks(4).zip(actual.chunks(4)) {
        if expected[3] == 0 && actual[3] == 0 {
            continue;
        }
        for (expected, actual) in expected.iter().zip(actual) {
            largest = largest.max(expected.abs_diff(*actual));
            sum += f64::from(expected.abs_diff(*actual));
        }
    }
    #[expect(clippy::cast_precision_loss, reason = "a small image")]
    let mean = sum / expected.len() as f64;
    (largest, mean)
}

/// Compares an image with the recorded one. Gives the largest difference
/// of the frames.
fn compare(name: &str, expected: &Json, actual: &Image) -> (u8, f64) {
    assert_eq!(expected["loops"], json!(actual.loops()), "{name}: loops");
    let expected = frames(expected);
    assert_eq!(expected.len(), actual.frames().len(), "{name}: frames");
    let (mut largest, mut mean) = (0, 0.0_f64);
    for ((size, delay, pixels), frame) in expected.iter().zip(actual.frames()) {
        assert_eq!(*size, frame.pixels.dimensions(), "{name}: size");
        assert!((delay - frame.delay).abs() < 1e-9, "{name}: delay");
        let difference = difference(pixels, frame.pixels.as_raw());
        largest = largest.max(difference.0);
        mean = mean.max(difference.1);
    }
    (largest, mean)
}

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// The sources of the recording, and what the recorded calls give.
fn replay(format: &str) -> Vec<(String, Json, Result<Vec<u8>, Thrown>)> {
    let recording = recording();
    let sources: HashMap<&str, Vec<u8>> = recording["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|source| {
            let binary = base64::decode(source["binary"].as_str().unwrap().as_bytes());
            (source["name"].as_str().unwrap(), binary)
        })
        .collect();
    let file = TempFile(env::temp_dir().join(format!("crop_{format}_{}", process::id())));
    let cases = recording["cases"].as_array().unwrap().iter();
    cases
        .filter(|case| case["format"] == format)
        .map(|case| {
            fs::write(&file.0, &sources[case["source"].as_str().unwrap()]).unwrap();
            let manager = ImageManager::using_driver_class(GD_DRIVER).unwrap();
            let mut crop = Crop::new(manager, file.0.to_string_lossy());
            crop.set_options(&case["options"].to_string()).unwrap();
            if let Some(max) = case["max"].as_array() {
                crop.set_cropped_max_size(max[0].as_i64().unwrap(), max[1].as_i64().unwrap());
            }
            let quality = case["quality"].as_i64().unwrap();
            let name = format!(
                "{} {} {} {format} {quality}",
                case["source"], case["options"], case["max"]
            );
            (name, case.clone(), crop.get_cropped_image(format, quality))
        })
        .collect()
}

/// Whether a case has the same pixels in PHP: libgd and the `image` crate
/// calculate the pixels of a scaled or a freely turned image differently.
fn is_exact(case: &Json) -> bool {
    case["max"].is_null() && case["options"]["rotate"].as_i64().unwrap() % 90 == 0
}

#[test]
fn reads_the_frames_that_php_reads() {
    let recording = recording();
    for source in recording["sources"].as_array().unwrap() {
        let name = source["name"].as_str().unwrap();
        let binary = base64::decode(source["binary"].as_str().unwrap().as_bytes());
        let image = Image::decode(&binary).unwrap();
        let (largest, _) = compare(name, &source["image"], &image);
        // GD has 7 bits for the opacity.
        let limit = u8::from(name == "alpha");
        assert!(largest <= limit, "{name}: {largest}");
    }
}

#[rstest]
#[case::gif("gif", 37)]
#[case::png("png", 36)]
fn crops_all_frames_as_php(#[case] format: &str, #[case] count: usize) {
    let cases = replay(format);
    for (name, case, result) in &cases {
        let image = Image::decode(result.as_ref().unwrap()).unwrap();
        let (largest, mean) = compare(name, &case["image"], &image);
        // Nearly all pixels are equal: the port rounds some points at an
        // edge otherwise, and the 256 colours of a GIF are others.
        let (largest_limit, mean_limit) = match (format, is_exact(case)) {
            ("png", true) if case["source"] != "alpha" => (0, 0.0),
            ("gif", true) if case["source"] != "alpha" && case["source"] != "opaque" => (4, 2.0),
            (_, true) => (45, 6.0),
            (_, false) => (255, 5.0),
        };
        assert!(
            largest <= largest_limit && mean <= mean_limit,
            "{name}: {largest} {mean:.2}"
        );
    }
    assert_eq!(cases.len(), count);
}

fn assert_thrown(name: &str, case: &Json, error: &Thrown) {
    let actual = json!([error.class, error.message.to_string_lossy()]);
    assert_eq!(case["throws"], actual, "{name}");
}

#[cfg(feature = "webp-lossy")]
#[test]
fn writes_the_webp_images_of_php() {
    let cases = replay("webp");
    for (name, case, result) in &cases {
        match result {
            Err(error) => assert_thrown(name, case, error),
            Ok(binary) => {
                let image = Image::decode(binary).unwrap();
                assert_eq!(compare(name, &case["image"], &image), (0, 0.0), "{name}");
                assert_eq!(case["length"], json!(binary.len()), "{name}: length");
            }
        }
    }
    assert_eq!(cases.len(), 17);
}

/// Another encoder makes the AVIF images, and the port cannot read them.
/// This test compares the errors, and looks at the type and size of the
/// images.
#[test]
fn writes_avif_images() {
    let cases = replay("avif");
    for (name, case, result) in &cases {
        match result {
            Err(error) if case["throws"].is_array() => assert_thrown(name, case, error),
            Err(error) if cfg!(feature = "avif") => panic!("{name}: {error:?}"),
            Err(error) => {
                assert_eq!(
                    error.message.to_string_lossy(),
                    "Class 'AvifEncoder' is not supported by GD driver"
                );
            }
            Ok(binary) => {
                assert_eq!(&binary[4..12], b"ftypavif", "{name}");
                // The property with the size: 40 x 30.
                let size = b"ispe\0\0\0\0\0\0\0\x28\0\0\0\x1e";
                assert!(
                    binary.windows(size.len()).any(|part| part == size),
                    "{name}"
                );
            }
        }
    }
    assert_eq!(cases.len(), 16);
}

#[test]
fn a_turned_image_without_a_pixel_is_an_error() {
    let mut out = Vec::new();
    RgbImage::new(1, 1)
        .write_with_encoder(PngEncoder::new(&mut out))
        .unwrap();
    let manager = ImageManager::using_driver_class(GD_DRIVER).unwrap();
    let mut image = manager.decode_binary(&out).unwrap();
    let error = image.rotate(30.0).unwrap_err();
    assert_eq!(error.class, MODIFIER_EXCEPTION);
}
