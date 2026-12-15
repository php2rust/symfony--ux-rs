//! Helpers of the tests: transformations, PHP arrays and exception
//! checks.
//!
//! Upstream: none

use std::fmt::Debug;

use php_value::{PhpArray, Value};
use symfony_ux_image::{Error, Fit, ImageTransformation};

/// `new ImageTransformation($path, $width, $height, $fit, $format,
/// $quality, $operations)`.
pub fn transformation(
    path: &str,
    width: Option<i64>,
    height: Option<i64>,
    fit: Option<Fit>,
    format: Option<&str>,
    quality: Option<i64>,
    operations: &[(&str, Value)],
) -> ImageTransformation {
    ImageTransformation::with(
        path,
        width,
        height,
        fit,
        format.map(str::to_owned),
        quality,
        map(operations),
    )
    .unwrap()
}

/// A PHP array literal: `[key => value, ...]`.
pub fn map(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    array
}

/// `expectException($class)` and `expectExceptionMessage($message)` (a
/// substring, as PHPUnit checks it).
#[track_caller]
pub fn assert_error<T: Debug>(result: Result<T, Error>, class: &str, message: &str) {
    let error = result.expect_err("an exception");
    assert!(error.is_a(class), "{error} is not a {class}");
    assert!(
        error.message().contains(message),
        "\"{}\" does not contain \"{message}\"",
        error.message()
    );
}

/// The class `Symfony\UX\Image\Exception\InvalidArgumentException`.
pub const INVALID_ARGUMENT: &str = "Symfony\\UX\\Image\\Exception\\InvalidArgumentException";

/// The class `Symfony\UX\Image\Exception\IncompleteDsnException`.
pub const INCOMPLETE_DSN: &str = "Symfony\\UX\\Image\\Exception\\IncompleteDsnException";
