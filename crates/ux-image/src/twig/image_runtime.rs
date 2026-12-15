//! `ImageRuntime` (internal): renders the `ux_image`, `ux_picture` and
//! `ux_image_url` Twig functions.
//!
//! Upstream reads the Twig environment's `EscaperRuntime` from its
//! `$twig` constructor argument; here the functions take it from the
//! environment that renders them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image src/Twig/ImageRuntime.php

#![expect(
    clippy::disallowed_types,
    reason = "the renderer and the URL generator are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime::{Call, R};

use super::image_markup;
use super::render_options_factory::{self, Argument};
use crate::exception::{Error, ErrorClass};
use crate::image_url_generator::{GenerateOptions, ImageUrlGenerator};
use crate::php::{join_keys, key_string};
use crate::renderer::image_renderer_interface::SharedImageRenderer;

/// The parameters of `ImageUrlGenerator::generate()`, in order.
const GENERATE_PARAMETERS: [&str; 8] = [
    "src",
    "width",
    "height",
    "fit",
    "format",
    "quality",
    "operations",
    "preset",
];

/// `final class ImageRuntime implements RuntimeExtensionInterface`.
#[derive(Debug, Clone)]
pub struct ImageRuntime {
    renderer: SharedImageRenderer,
    url_generator: Arc<ImageUrlGenerator>,
}

impl ImageRuntime {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Twig\\ImageRuntime";

    /// `new ImageRuntime($renderer, $urlGenerator, $twig)`.
    #[must_use]
    pub const fn new(renderer: SharedImageRenderer, url_generator: Arc<ImageUrlGenerator>) -> Self {
        Self {
            renderer,
            url_generator,
        }
    }

    /// `renderUrl($src, $options)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown option or an invalid
    /// value, a `TypeError` for a value of the wrong type.
    pub fn render_url(&self, src: &str, options: &PhpArray) -> Result<String, Error> {
        let known = &GenerateOptions::NAMES;
        let unknown: Vec<&Key> = options
            .keys()
            .filter(|key| !known.contains(&key_string(key).as_str()))
            .collect();
        if !unknown.is_empty() {
            return Err(Error::invalid_argument(format!(
                "Unknown image URL option \"{}\": expected one of \"{}\".",
                join_keys(unknown),
                known.join("\", \"")
            )));
        }

        let argument = Argument {
            class: ImageUrlGenerator::CLASS,
            method: "generate",
            parameters: &GENERATE_PARAMETERS,
        };
        let mut generate = GenerateOptions::default();
        // array_filter($options, static fn (mixed $value): bool => null !== $value)
        for (key, value) in options.iter().filter(|(_, value)| !value.is_null()) {
            let name = key_string(key);
            match name.as_str() {
                "width" => generate.width = argument.nullable_int(&name, value)?,
                "height" => generate.height = argument.nullable_int(&name, value)?,
                "fit" => {
                    let fit = Argument {
                        class: "Symfony\\UX\\Image\\Twig\\RenderOptionsFactory",
                        method: "fit",
                        parameters: &["fit"],
                    }
                    .string("fit", value)?;
                    generate.fit = Some(render_options_factory::fit(&fit)?);
                }
                "format" => generate.format = argument.nullable_string(&name, value)?,
                "quality" => generate.quality = argument.nullable_int(&name, value)?,
                "operations" => {
                    generate.operations = match value {
                        Value::Array(operations) => operations.clone(),
                        other => return Err(argument.type_error(&name, "array", other)),
                    };
                }
                "preset" => generate.preset = argument.nullable_string(&name, value)?,
                _ => {}
            }
        }

        self.url_generator.generate(src, generate)
    }

    /// `renderImage($src, $alt, $options, $attributes)`, with the
    /// environment's escaper.
    ///
    /// # Errors
    ///
    /// The errors of the options, of the renderer and of the markup.
    pub fn render_image(
        &self,
        src: &str,
        alt: &str,
        options: &PhpArray,
        attributes: PhpArray,
        escaper: EscaperRuntime,
    ) -> Result<String, twig::Error> {
        let rendered = self
            .renderer
            .render(
                src,
                alt,
                &render_options_factory::create_from_array(options).map_err(|e| twig_error(&e))?,
            )
            .map_err(|e| twig_error(&e))?;
        image_markup::img(
            &rendered,
            &ComponentAttributes::new(image_markup::normalize_attributes(attributes)?, escaper),
        )
    }

    /// `renderPicture($src, $alt, $options, $attributes)`, with the
    /// environment's escaper.
    ///
    /// # Errors
    ///
    /// The errors of the options, of the renderer and of the markup.
    pub fn render_picture(
        &self,
        src: &str,
        alt: &str,
        options: &PhpArray,
        attributes: PhpArray,
        escaper: EscaperRuntime,
    ) -> Result<String, twig::Error> {
        let rendered = self
            .renderer
            .render_picture(
                src,
                alt,
                &render_options_factory::create_from_array(options).map_err(|e| twig_error(&e))?,
            )
            .map_err(|e| twig_error(&e))?;
        image_markup::picture(
            &rendered,
            &ComponentAttributes::new(image_markup::normalize_attributes(attributes)?, escaper),
        )
    }
}

/// A package error as a Twig error (the exception it is, which the
/// template wraps in a `RuntimeError`).
#[must_use]
pub fn twig_error(error: &Error) -> twig::Error {
    twig::Error::exception(error.class().name(), error.message())
}

/// A `string` parameter of `method` (coercive mode).
fn string_argument(method: &str, position: usize, name: &str, value: &Value) -> R<String> {
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(value
            .to_php_string()
            .map_or_else(String::new, |s| PhpString::to_string_lossy(&s).into_owned())),
        Value::Object(object) if object.is_stringable() => Ok(value
            .to_php_string()
            .map_or_else(String::new, |s| PhpString::to_string_lossy(&s).into_owned())),
        other => Err(type_error(method, position, name, "string", other)),
    }
}

/// An `array` parameter of `method`.
fn array_argument(method: &str, position: usize, name: &str, value: &Value) -> R<PhpArray> {
    match value {
        Value::Array(array) => Ok(array.clone()),
        other => Err(type_error(method, position, name, "array", other)),
    }
}

/// PHP's `TypeError` for argument `position` of `ImageRuntime::method()`.
fn type_error(method: &str, position: usize, name: &str, ty: &str, given: &Value) -> twig::Error {
    twig_error(&Error::new(
        ErrorClass::Type,
        format!(
            "{}::{method}(): Argument #{position} (${name}) must be of type {ty}, {} given",
            ImageRuntime::CLASS,
            given.debug_type()
        ),
    ))
}

/// The arguments of `renderImage()` and `renderPicture()`.
fn render_arguments(method: &str, arguments: &[Value]) -> R<(String, String, PhpArray, PhpArray)> {
    let value = |index: usize| arguments.get(index).cloned().unwrap_or_default();
    let optional_array = |index: usize, name: &str| {
        arguments.get(index).map_or_else(
            || Ok(PhpArray::new()),
            |value| array_argument(method, index + 1, name, value),
        )
    };
    Ok((
        string_argument(method, 1, "src", &value(0))?,
        string_argument(method, 2, "alt", &value(1))?,
        optional_array(2, "options")?,
        optional_array(3, "attributes")?,
    ))
}

/// The `ux_image` function: `ImageRuntime::renderImage(...)`.
///
/// # Errors
///
/// The runtime's errors, as Twig errors.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of a Twig function callable"
)]
pub fn ux_image_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let (src, alt, options, attributes) = render_arguments("renderImage", &arguments)?;
    let runtime = call.env.runtime_of::<ImageRuntime>(ImageRuntime::CLASS)?;
    let escaper = call.env.escaper().clone();
    let html = runtime.render_image(&src, &alt, &options, attributes, escaper)?;
    Ok(Value::String(PhpString::from(html)))
}

/// The `ux_picture` function: `ImageRuntime::renderPicture(...)`.
///
/// # Errors
///
/// The runtime's errors, as Twig errors.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of a Twig function callable"
)]
pub fn ux_picture_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let (src, alt, options, attributes) = render_arguments("renderPicture", &arguments)?;
    let runtime = call.env.runtime_of::<ImageRuntime>(ImageRuntime::CLASS)?;
    let escaper = call.env.escaper().clone();
    let html = runtime.render_picture(&src, &alt, &options, attributes, escaper)?;
    Ok(Value::String(PhpString::from(html)))
}

/// The `ux_image_url` function: `ImageRuntime::renderUrl(...)`.
///
/// # Errors
///
/// The runtime's errors, as Twig errors.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of a Twig function callable"
)]
pub fn ux_image_url_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let src = string_argument(
        "renderUrl",
        1,
        "src",
        &arguments.first().cloned().unwrap_or_default(),
    )?;
    let options = match arguments.get(1) {
        None => PhpArray::new(),
        Some(value) => array_argument("renderUrl", 2, "options", value)?,
    };
    let runtime = call.env.runtime_of::<ImageRuntime>(ImageRuntime::CLASS)?;
    let url = runtime
        .render_url(&src, &options)
        .map_err(|e| twig_error(&e))?;
    Ok(Value::String(PhpString::from(url)))
}
