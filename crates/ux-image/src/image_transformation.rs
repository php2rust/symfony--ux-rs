//! `ImageTransformation`: a single image output, normalised across
//! providers.
//!
//! Upstream: symfony/ux-image src/ImageTransformation.php

use php_value::PhpArray;

use crate::exception::Error;
use crate::fit::Fit;

/// `final class ImageTransformation`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageTransformation {
    /// `$path`.
    pub path: String,
    /// `$width`.
    pub width: Option<i64>,
    /// `$height`.
    pub height: Option<i64>,
    /// `$fit`.
    pub fit: Option<Fit>,
    /// `$format`.
    pub format: Option<String>,
    /// `$quality`.
    pub quality: Option<i64>,
    /// Provider-specific extras: operation names to scalar values.
    pub operations: PhpArray,
}

impl ImageTransformation {
    /// `new ImageTransformation($path)`, with every other argument left to
    /// its default.
    pub fn new(path: impl Into<String>) -> Result<Self, Error> {
        Self::with(path, None, None, None, None, None, PhpArray::new())
    }

    /// `new ImageTransformation($path, $width, $height, $fit, $format,
    /// $quality, $operations)`.
    pub fn with(
        path: impl Into<String>,
        width: Option<i64>,
        height: Option<i64>,
        fit: Option<Fit>,
        format: Option<String>,
        quality: Option<i64>,
        operations: PhpArray,
    ) -> Result<Self, Error> {
        let path = path.into();
        if path
            .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
            .is_empty()
        {
            return Err(Error::invalid_argument("The image path must not be empty."));
        }
        if path
            .split('/')
            .any(|segment| segment == "." || segment == "..")
        {
            return Err(Error::invalid_argument(format!(
                "The image path \"{path}\" must not contain a \".\" or \"..\" segment."
            )));
        }
        if let Some(width) = width.filter(|width| *width < 1) {
            return Err(Error::invalid_argument(format!(
                "The image width must be a positive integer, {width} given."
            )));
        }
        if let Some(height) = height.filter(|height| *height < 1) {
            return Err(Error::invalid_argument(format!(
                "The image height must be a positive integer, {height} given."
            )));
        }
        if let Some(quality) = quality.filter(|quality| !(1..=100).contains(quality)) {
            return Err(Error::invalid_argument(format!(
                "The image quality must be between 1 and 100, {quality} given."
            )));
        }
        Ok(Self {
            path,
            width,
            height,
            fit,
            format,
            quality,
            operations,
        })
    }
}
