//! Port of `Symfony\UX\Cropperjs\Model\Crop`: the file to crop and the
//! crop that cropper.js chose (`options`, JSON), which makes the cropped
//! image or a thumbnail of it.
//!
//! The port runs the intervention/image 4 branches
//! ([`InterventionImage::major()`] is 4), on the stand-in of
//! [`crate::intervention::image_manager`]. [`CropObject`] is the PHP
//! object of a crop, the data of a `CropperType` form.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-cropperjs src/Model/Crop.php

use std::fs;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php_value::json::{decode_assoc, encode};
use php_value::numeric::{Number, numeric_value};
use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpObject, Thrown, Value, php_array};

use crate::intervention::image_manager::{ImageInterface, ImageManager};
use crate::intervention::intervention_image::InterventionImage;

/// `Crop::class`.
pub const CLASS: &str = "Symfony\\UX\\Cropperjs\\Model\\Crop";

/// `class Crop`.
#[derive(Debug, Clone)]
pub struct Crop {
    image_manager: ImageManager,
    filename: String,
    max_width: Option<i64>,
    max_height: Option<i64>,
    options: Value,
}

/// A `TypeError` of an internal function's argument.
fn type_error(function: &str, value: &Value) -> Thrown {
    let given = match value {
        Value::Null => "null".to_owned(),
        Value::Bool(_) => "bool".to_owned(),
        Value::Int(_) => "int".to_owned(),
        Value::Float(_) => "float".to_owned(),
        Value::String(_) => "string".to_owned(),
        Value::Array(_) => "array".to_owned(),
        Value::Object(object) => object.class().to_owned(),
        Value::Resource(_) => "resource".to_owned(),
    };
    Thrown::new(
        "TypeError",
        format!("{function}(): Argument #1 ($num) must be of type int|float, {given} given"),
        0,
    )
}

/// `$value` passed to an `int|float` parameter in coercive mode: a
/// number, or a numeric string; `null` is 0 (deprecated) and a bool its
/// int.
fn number(function: &str, value: &Value) -> Result<f64, Thrown> {
    #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
    match value {
        Value::Null => Ok(0.0),
        Value::Bool(b) => Ok(f64::from(u8::from(*b))),
        Value::Int(i) => Ok(*i as f64),
        Value::Float(f) => Ok(*f),
        Value::String(s) => match numeric_value(s.as_bytes()) {
            Some(Number::Int(i)) => Ok(i as f64),
            Some(Number::Float(f)) => Ok(f),
            None => Err(type_error(function, value)),
        },
        _ => Err(type_error(function, value)),
    }
}

/// `(int) round($value)`.
const fn round_int(value: f64) -> i64 {
    let rounded = value.round();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "PHP's (int) of a float in range"
    )]
    if rounded.is_finite() {
        rounded as i64
    } else {
        0
    }
}

impl Crop {
    /// `new Crop($imageManager, $filename)`.
    #[must_use]
    pub fn new(image_manager: ImageManager, filename: impl Into<String>) -> Self {
        Self {
            image_manager,
            filename: filename.into(),
            max_width: None,
            max_height: None,
            options: Value::Array(php_array![
                "x" => 0,
                "y" => 0,
                "width" => Value::Null,
                "height" => Value::Null,
                "rotate" => 0,
            ]),
        }
    }

    /// `$this->options[$key]`, `null` when missing.
    fn option(&self, key: &str) -> Value {
        self.options
            .as_array()
            .and_then(|options| options.get(&Key::from(key)))
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `getCroppedThumbnail($maxWidth, $maxHeight, $format, $quality)`.
    ///
    /// # Errors
    ///
    /// What intervention/image throws, or a `TypeError` for options that
    /// are not numbers.
    pub fn get_cropped_thumbnail(
        &self,
        max_width: i64,
        max_height: i64,
        format: &str,
        quality: i64,
    ) -> Result<Vec<u8>, Thrown> {
        let mut image = self.create_cropped_image()?;

        Self::scale_down(&mut *image, max_width, max_height)?;
        self.rotate(&mut *image)?;

        Self::encode(&*image, format, quality)
    }

    /// `getCroppedImage($format, $quality)`.
    ///
    /// # Errors
    ///
    /// What intervention/image throws, or a `TypeError` for options that
    /// are not numbers.
    pub fn get_cropped_image(&self, format: &str, quality: i64) -> Result<Vec<u8>, Thrown> {
        let mut image = self.create_cropped_image()?;

        // Max size
        if let (Some(max_width), Some(max_height)) = (self.max_width, self.max_height)
            && max_width != 0
            && max_height != 0
        {
            Self::scale_down(&mut *image, max_width, max_height)?;
        }

        self.rotate(&mut *image)?;

        Self::encode(&*image, format, quality)
    }

    /// `createCroppedImage()`.
    fn create_cropped_image(&self) -> Result<Box<dyn ImageInterface>, Thrown> {
        // file_get_contents() returns false on failure, which the
        // coercive `string` parameter makes ''.
        let binary = fs::read(&self.filename).unwrap_or_default();

        let mut image = self.image_manager.decode_binary(&binary)?;

        // Crop
        let width = self.option("width");
        let height = self.option("height");
        if width.is_truthy() && height.is_truthy() {
            let axis = |offset: &str, size: &Value, image_size: u32| -> Result<_, Thrown> {
                Ok(Self::bound_to_the_image(
                    number("boundToTheImage", &self.option(offset))?,
                    number("boundToTheImage", size)?,
                    f64::from(image_size),
                ))
            };
            let (x, width) = axis("x", &width, image.width())?;
            let (y, height) = axis("y", &height, image.height())?;

            image.crop(width, height, x, y)?;
        }

        Ok(image)
    }

    /// `boundToTheImage($offset, $size, $imageSize)`: the offset and the
    /// size of the cropped area on one axis.
    ///
    /// Intervention Image allocates the cropped area at its full size, and
    /// its GD driver iterates over the distance to it.
    fn bound_to_the_image(mut offset: f64, mut size: f64, image_size: f64) -> (i64, i64) {
        if size > image_size {
            // Keep the pixels of the image that the area covers, without the empty space around them
            if offset < 0.0 {
                offset = (offset + size - image_size).min(0.0);
            }
            size = image_size;
        }

        // Beyond these bounds, the cropped area covers no pixel of the image
        let offset = offset.min(image_size).max(-size);

        (round_int(offset), round_int(size))
    }

    /// `scaleDown($image, $maxWidth, $maxHeight)`.
    fn scale_down(
        image: &mut dyn ImageInterface,
        max_width: i64,
        max_height: i64,
    ) -> Result<(), Thrown> {
        image.scale_down(max_width, max_height)
    }

    /// `rotate($image)`: v4 already turns clockwise, like cropper.js.
    fn rotate(&self, image: &mut dyn ImageInterface) -> Result<(), Thrown> {
        let rotate = self.option("rotate");
        if !rotate.is_truthy() {
            return Ok(());
        }

        debug_assert_eq!(InterventionImage::V4, InterventionImage::major());
        image.rotate(number("rotate", &rotate)?)
    }

    /// `encode($image, $format, $quality)`.
    fn encode(image: &dyn ImageInterface, format: &str, quality: i64) -> Result<Vec<u8>, Thrown> {
        image.encode_using_file_extension(format, quality)
    }

    /// `getOptions()`: `json_encode($this->options)`.
    #[must_use]
    pub fn get_options(&self) -> String {
        encode(&self.options, 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default()
    }

    /// `setOptions($options)`: a JSON object, whose numeric options are
    /// finite numbers.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for other options.
    pub fn set_options(&mut self, options: &str) -> Result<&mut Self, Thrown> {
        let invalid = |message: String| Thrown::new("InvalidArgumentException", message, 0);
        let decoded = match decode_assoc(options.as_bytes(), 512, false) {
            Ok(Value::Array(decoded)) if decoded.is_empty() || !decoded.is_list() => decoded,
            _ => {
                return Err(invalid(
                    "The crop options must be a JSON object.".to_owned(),
                ));
            }
        };

        for key in ["x", "y", "width", "height", "rotate", "scaleX", "scaleY"] {
            let is_valid = match decoded.get(&Key::from(key)) {
                None | Some(Value::Null | Value::Int(_)) => true,
                Some(Value::Float(number)) => number.is_finite(),
                Some(_) => false,
            };
            if !is_valid {
                return Err(invalid(format!(
                    "The crop option \"{key}\" must be a finite number."
                )));
            }
        }

        for key in ["width", "height"] {
            let is_negative = match decoded.get(&Key::from(key)) {
                Some(Value::Int(number)) => *number < 0,
                Some(Value::Float(number)) => *number < 0.0,
                _ => false,
            };
            if is_negative {
                return Err(invalid(format!(
                    "The crop option \"{key}\" must not be negative."
                )));
            }
        }

        self.options = Value::Array(decoded);

        Ok(self)
    }

    /// `setDefaultOptions($options)`: the known keys that `options` sets.
    pub fn set_default_options(&mut self, options: &PhpArray) -> &mut Self {
        if let Value::Array(current) = &mut self.options {
            let keys: Vec<Key> = current.keys().cloned().collect();
            for key in keys {
                if let Some(value) = options.get(&key).filter(|v| !v.is_null()) {
                    current.insert(key, value.clone());
                }
            }
        }

        self
    }

    /// `setCroppedMaxSize($maxWidth, $maxHeight)`.
    pub const fn set_cropped_max_size(&mut self, max_width: i64, max_height: i64) -> &mut Self {
        self.max_width = Some(max_width);
        self.max_height = Some(max_height);

        self
    }
}

/// A [`Crop`] as a PHP object: the data of a `CropperType` form, whose
/// `options` field reads `getOptions()` and writes `setOptions()`.
#[derive(Debug)]
pub struct CropObject(Mutex<Crop>);

impl CropObject {
    /// The PHP value of `crop`.
    #[must_use]
    pub fn value(crop: Crop) -> Value {
        Value::Object(new_object(Self(Mutex::new(crop))))
    }

    /// The crop.
    #[expect(
        clippy::disallowed_methods,
        reason = "each setter replaces whole fields, so a poisoned lock holds a whole crop"
    )]
    pub fn crop(&self) -> MutexGuard<'_, Crop> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The crop of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Crop> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| object.crop().clone())
    }
}

/// A string argument (coercive mode).
fn string_argument(arguments: &[Value], index: usize) -> Option<String> {
    arguments
        .get(index)
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

/// An int argument (coercive mode).
fn int_argument(arguments: &[Value], index: usize) -> Option<i64> {
    arguments.get(index).and_then(|value| match value {
        Value::Int(i) => Some(*i),
        _ => None,
    })
}

impl PhpObject for CropObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "getCroppedThumbnail",
            "getCroppedImage",
            "getOptions",
            "setOptions",
            "setDefaultOptions",
            "setCroppedMaxSize",
        ]
        .map(String::from)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let bytes = |result: Result<Vec<u8>, Thrown>| result.map(Value::string);
        Some(match name.to_ascii_lowercase().as_str() {
            "getoptions" => Ok(Value::from(self.crop().get_options())),
            "setoptions" => self
                .crop()
                .set_options(&string_argument(arguments, 0).unwrap_or_default())
                .map(|_| Value::Null),
            "setdefaultoptions" => {
                let options = arguments
                    .first()
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                self.crop().set_default_options(&options);
                Ok(Value::Null)
            }
            "setcroppedmaxsize" => {
                self.crop()
                    .set_cropped_max_size(int_argument(arguments, 0)?, int_argument(arguments, 1)?);
                Ok(Value::Null)
            }
            "getcroppedimage" => bytes(self.crop().get_cropped_image(
                &string_argument(arguments, 0).unwrap_or_else(|| "jpg".to_owned()),
                int_argument(arguments, 1).unwrap_or(80),
            )),
            "getcroppedthumbnail" => bytes(self.crop().get_cropped_thumbnail(
                int_argument(arguments, 0)?,
                int_argument(arguments, 1)?,
                &string_argument(arguments, 2).unwrap_or_else(|| "jpg".to_owned()),
                int_argument(arguments, 3).unwrap_or(80),
            )),
            _ => return None,
        })
    }
}
