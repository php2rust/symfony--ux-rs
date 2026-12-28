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
use std::time::Instant;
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
    crop.set_options(&json).unwrap();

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
fn testGetCroppedImageFarOutsideOfTheImage(#[case] driver: &str, test_image: TempFile) {
    let options = php_array!["x" => 20000, "y" => 20000, "width" => 50, "height" => 40];
    let crop = create_crop(driver, options, &test_image);

    let start = Instant::now();
    let image = imagecreatefromstring(&crop.get_cropped_image("png", 80).unwrap());

    assert!(start.elapsed().as_secs() < 1);
    assert_eq!((50, 40), (image.width(), image.height()));
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImagePartlyOutsideOfTheImage(#[case] driver: &str) {
    let source = create_two_color_image();

    // The 50x40 region at x=-25 covers 25 columns of the red (left) half
    let options = php_array!["x" => -25, "y" => 10, "width" => 50, "height" => 40];
    let result = create_crop(driver, options, &source)
        .get_cropped_image("png", 80)
        .unwrap();

    let image = imagecreatefromstring(&result);
    assert_eq!((50, 40), (image.width(), image.height()));

    let (red, blue) = red_and_blue(&image, 40, 20);
    assert!(
        red > 200,
        "Red channel should be high (region overlaps the red half)"
    );
    assert!(
        blue < 80,
        "Blue channel should be low (region overlaps the red half)"
    );
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImageLargerThanTheImage(#[case] driver: &str, test_image: TempFile) {
    let options = php_array!["x" => 0, "y" => 0, "width" => 10000, "height" => 10000];
    let crop = create_crop(driver, options, &test_image);

    let start = Instant::now();
    let image = imagecreatefromstring(&crop.get_cropped_image("png", 80).unwrap());

    assert!(start.elapsed().as_secs() < 1);
    assert_eq!((200, 100), (image.width(), image.height()));
}

#[rstest]
#[case::gd(GD_DRIVER)]
fn testGetCroppedImageLargerThanTheImageKeepsThePixelsItCovers(#[case] driver: &str) {
    let source = create_two_color_image();

    // The 300x120 region at (-150, -10) covers the columns 0 to 149 of the 200x100 image
    let options = php_array!["x" => -150, "y" => -10, "width" => 300, "height" => 120];
    let result = create_crop(driver, options, &source)
        .get_cropped_image("png", 80)
        .unwrap();

    let image = imagecreatefromstring(&result);
    assert_eq!((200, 100), (image.width(), image.height()));

    let (red, blue) = red_and_blue(&image, 100, 50);
    assert!(red > 200, "The column 50 of the image should be red");
    assert!(blue < 80, "The column 50 of the image should not be blue");

    let (red, blue) = red_and_blue(&image, 175, 50);
    assert!(blue > 200, "The column 125 of the image should be blue");
    assert!(red < 80, "The column 125 of the image should not be red");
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

/// `new Crop(...)` with the GD driver.
fn crop_of(test_image: &TempFile) -> Crop {
    Crop::new(
        create_image_manager(GD_DRIVER),
        test_image.0.to_string_lossy().into_owned(),
    )
}

#[rstest]
#[case::cropperjs_output(
    r#"{"x":10.5,"y":0,"width":100.2,"height":50,"rotate":-90,"scaleX":1,"scaleY":-1}"#
)]
fn testSetOptionsAcceptsCropperjsOutput(test_image: TempFile, #[case] options: &str) {
    let mut crop = crop_of(&test_image);
    crop.set_options(options).unwrap();
    assert_eq!(options, crop.get_options());
}

#[rstest]
fn testSetOptionsAcceptsNullDimensions(test_image: TempFile) {
    let options = r#"{"x":0,"y":0,"width":null,"height":null,"rotate":0}"#;
    let mut crop = crop_of(&test_image);
    crop.set_options(options).unwrap();
    assert_eq!(options, crop.get_options());
}

#[rstest]
fn testSetOptionsKeepsUnknownKeys(test_image: TempFile) {
    let options = r#"{"width":10,"height":10,"x":0,"y":0,"extra":"value"}"#;
    let mut crop = crop_of(&test_image);
    crop.set_options(options).unwrap();
    assert_eq!(options, crop.get_options());
}

#[rstest]
#[case::invalid_json("{not json")]
#[case::empty_string("")]
#[case::json_null("null")]
#[case::json_string(r#""abc""#)]
#[case::json_number("42")]
#[case::json_boolean("true")]
#[case::json_list("[1,2]")]
#[case::array_width(r#"{"width":[1],"height":2}"#)]
#[case::object_height(r#"{"width":1,"height":{"a":1}}"#)]
#[case::string_width(r#"{"width":"x","height":2}"#)]
#[case::numeric_string_width(r#"{"width":"10","height":2}"#)]
#[case::boolean_x(r#"{"width":1,"height":2,"x":true}"#)]
#[case::string_rotate(r#"{"width":1,"height":2,"rotate":"90"}"#)]
#[case::infinite_width(r#"{"width":1e999,"height":2}"#)]
#[case::infinite_scale_x(r#"{"scaleX":-1e999}"#)]
#[case::negative_width(r#"{"width":-10000,"height":2}"#)]
#[case::negative_height(r#"{"width":1,"height":-10000}"#)]
fn testSetOptionsRejectsInvalidOptions(test_image: TempFile, #[case] options: &str) {
    let mut crop = crop_of(&test_image);
    let e = crop.set_options(options).unwrap_err();
    assert_eq!("InvalidArgumentException", e.class);
}
