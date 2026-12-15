//! Port of tests/Model/CropTest.php.
//!
//! `provideDrivers()` gives the GD driver only: the Imagick extension is
//! not loaded. The test images are made here, as upstream's `setUp()`
//! makes them with GD.
//!
//! Upstream: symfony/ux-cropperjs tests/Model/CropTest.php

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, process};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use php_value::json::encode;
use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_ux_cropperjs::intervention::image_manager::{Driver, GD_DRIVER, ImageManager};
use symfony_ux_cropperjs::intervention::intervention_image::InterventionImage;
use symfony_ux_cropperjs::model::crop::Crop;

/// A file under the system's temporary directory, removed when dropped
/// (`tearDown()`).
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// `tempnam(sys_get_temp_dir(), $prefix).$suffix`.
fn tempnam(prefix: &str, suffix: &str) -> TempFile {
    static UNIQUE: AtomicUsize = AtomicUsize::new(0);
    TempFile(env::temp_dir().join(format!(
        "{prefix}{}_{}{suffix}",
        process::id(),
        UNIQUE.fetch_add(1, Ordering::SeqCst)
    )))
}

/// `setUp()`: `imagejpeg(imagecreatetruecolor(200, 100), $path)`, a
/// black JPEG.
#[fixture]
fn test_image() -> TempFile {
    let file = tempnam("crop_test_", ".jpg");
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 75)
        .encode_image(&RgbImage::new(200, 100))
        .unwrap();
    fs::write(&file.0, bytes).unwrap();
    file
}

/// `createTwoColorImage()`: left half red, right half blue, as PNG.
fn create_two_color_image() -> TempFile {
    let file = tempnam("crop_test_two_color_", ".png");
    let image = RgbImage::from_fn(200, 100, |x, _| {
        if x < 100 {
            Rgb([255, 0, 0])
        } else {
            Rgb([0, 0, 255])
        }
    });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    fs::write(&file.0, bytes.into_inner()).unwrap();
    file
}

/// `createImageManager($driver)`: `ImageManager::usingDriver($driver)`.
fn create_image_manager(driver: &str) -> ImageManager {
    assert_eq!(InterventionImage::V4, InterventionImage::major());
    ImageManager::using_driver(Driver::from_class(driver).unwrap())
}

/// `createCrop($driver, $options, $imagePath)`.
fn create_crop(driver: &str, options: PhpArray, image_path: &TempFile) -> Crop {
    let mut crop = Crop::new(
        create_image_manager(driver),
        image_path.0.to_string_lossy().into_owned(),
    );

    // $options + [defaults]
    let mut merged = options;
    for (key, value) in php_array![
        "x" => 0,
        "y" => 0,
        "width" => Value::Null,
        "height" => Value::Null,
        "rotate" => 0,
    ]
    .iter()
    {
        if merged.get(key).is_none() {
            merged.insert(key.clone(), value.clone());
        }
    }
    let json = encode(&Value::Array(merged), 0, 512).unwrap().json.unwrap();
    crop.set_options(&json);

    crop
}

/// `imagecreatefromstring($result)`.
fn imagecreatefromstring(result: &[u8]) -> DynamicImage {
    image::load_from_memory(result).unwrap()
}

/// `imagecolorat($image, $x, $y)`'s red and blue channels.
fn red_and_blue(image: &DynamicImage, x: u32, y: u32) -> (u8, u8) {
    let pixel = image.to_rgb8().get_pixel(x, y).0;
    (pixel[0], pixel[2])
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImageWithRotation(#[case] driver: &str, test_image: TempFile) {
    let result = create_crop(driver, php_array!["rotate" => 90], &test_image)
        .get_cropped_image("jpg", 80)
        .unwrap();

    let image = imagecreatefromstring(&result);
    assert_eq!(100, image.width());
    assert_eq!(200, image.height());
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImageWithoutRotation(#[case] driver: &str, test_image: TempFile) {
    let result = create_crop(driver, PhpArray::new(), &test_image)
        .get_cropped_image("jpg", 80)
        .unwrap();

    let image = imagecreatefromstring(&result);
    assert_eq!(200, image.width());
    assert_eq!(100, image.height());
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImageRotatesClockwise(#[case] driver: &str) {
    // Source: left half red, right half blue (split at x = 100).
    // Cropper.js rotates clockwise for positive degrees, so a 90° rotation
    // moves the left (red) edge to the top and the right (blue) edge to the bottom.
    let source = create_two_color_image();

    let result = create_crop(driver, php_array!["rotate" => 90], &source)
        .get_cropped_image("png", 80)
        .unwrap();
    drop(source);

    let image = imagecreatefromstring(&result);
    assert_eq!(100, image.width());
    assert_eq!(200, image.height());

    let (red, blue) = red_and_blue(&image, 50, 30);
    assert!(
        red > 200,
        "Top should be red (clockwise: left edge rotates to the top)"
    );
    assert!(blue < 80, "Top should not be blue");

    let (red, blue) = red_and_blue(&image, 50, 170);
    assert!(
        blue > 200,
        "Bottom should be blue (clockwise: right edge rotates to the bottom)"
    );
    assert!(red < 80, "Bottom should not be red");
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImageCropsTheRequestedRegion(#[case] driver: &str) {
    // Source: left half red, right half blue (split at x = 100)
    let source = create_two_color_image();

    // The 50x40 region at x=120 sits entirely in the blue (right) half
    let result = create_crop(
        driver,
        php_array!["x" => 120, "y" => 10, "width" => 50, "height" => 40],
        &source,
    )
    .get_cropped_image("png", 80)
    .unwrap();
    drop(source);

    let image = imagecreatefromstring(&result);
    assert_eq!(
        50,
        image.width(),
        "Cropped width should match the requested region width"
    );
    assert_eq!(
        40,
        image.height(),
        "Cropped height should match the requested region height"
    );

    // Locks the crop(width, height, x, y) argument order: a swapped x/y would land in the red half
    let (red, blue) = red_and_blue(&image, 25, 20);
    assert!(
        red < 80,
        "Red channel should be low (region is in the blue half)"
    );
    assert!(
        blue > 200,
        "Blue channel should be high (region is in the blue half)"
    );
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImageRespectsMaxSize(#[case] driver: &str, test_image: TempFile) {
    let mut crop = create_crop(driver, PhpArray::new(), &test_image);
    crop.set_cropped_max_size(100, 100);

    let image = imagecreatefromstring(&crop.get_cropped_image("jpg", 80).unwrap());
    assert_eq!(100, image.width());
    assert_eq!(50, image.height());
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImageEncodesTheRequestedFormat(#[case] driver: &str, test_image: TempFile) {
    let result = create_crop(driver, PhpArray::new(), &test_image)
        .get_cropped_image("png", 80)
        .unwrap();

    assert_eq!(b"\x89PNG", &result[..4]);
    assert!(image::load_from_memory(&result).is_ok());
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedThumbnailWithRotation(#[case] driver: &str, test_image: TempFile) {
    let result = create_crop(driver, php_array!["rotate" => 90], &test_image)
        .get_cropped_thumbnail(200, 200, "jpg", 80)
        .unwrap();

    let image = imagecreatefromstring(&result);
    assert_eq!(100, image.width());
    assert_eq!(200, image.height());
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedThumbnailWithoutRotation(#[case] driver: &str, test_image: TempFile) {
    let result = create_crop(driver, PhpArray::new(), &test_image)
        .get_cropped_thumbnail(200, 200, "jpg", 80)
        .unwrap();

    let image = imagecreatefromstring(&result);
    assert_eq!(200, image.width());
    assert_eq!(100, image.height());
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedThumbnailDownscales(#[case] driver: &str, test_image: TempFile) {
    let result = create_crop(driver, PhpArray::new(), &test_image)
        .get_cropped_thumbnail(50, 50, "jpg", 80)
        .unwrap();

    let image = imagecreatefromstring(&result);
    assert_eq!(50, image.width());
    assert_eq!(25, image.height());
}
