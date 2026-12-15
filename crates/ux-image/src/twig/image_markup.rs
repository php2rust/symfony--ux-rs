//! `ImageMarkup` (internal): builds the HTML of a rendered image, shared
//! by the Twig functions and the components.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image src/Twig/ImageMarkup.php

use std::fmt::Write as _;

use php_value::html::htmlspecialchars;
use php_value::value::new_object;
use php_value::{PhpArray, PhpString, Value};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use twig::Error;
use twig_html_extra::html_attr::InlineStyle;

use crate::renderer::rendered_image::{AttributeValue, RenderedImage};

/// `$rendered->imgAttributes`, as the PHP array it is.
fn img_attributes(rendered: &RenderedImage) -> PhpArray {
    let mut attributes = PhpArray::new();
    for (name, value) in &rendered.img_attributes {
        let value = match value {
            AttributeValue::String(value) => Value::from(value.as_str()),
            AttributeValue::Map(map) => {
                let mut array = PhpArray::new();
                for (key, value) in map {
                    array.insert(key.as_str(), Value::from(value.as_str()));
                }
                Value::Array(array)
            }
        };
        attributes.insert(name.as_str(), value);
    }
    attributes
}

/// `new InlineStyle($value)` as a value.
fn inline_style(value: &Value) -> Result<Value, Error> {
    Ok(Value::Object(new_object(InlineStyle::new(value)?)))
}

/// `ImageMarkup::img($rendered, $attributes)`.
///
/// # Errors
///
/// The errors of `defaults()` and of the attributes' `__toString()`.
pub fn img(rendered: &RenderedImage, attributes: &ComponentAttributes) -> Result<String, Error> {
    let mut img_attributes = img_attributes(rendered);
    let style = img_attributes
        .get(&"style".into())
        .filter(|style| !style.is_null())
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()));
    img_attributes.insert("style", inline_style(&style)?);

    let html = attributes
        .defaults(&Value::Array(img_attributes))?
        .to_html()?;
    Ok(format!("<img{} />", html.to_string_lossy()))
}

/// `ImageMarkup::picture($rendered, $attributes)`.
///
/// # Errors
///
/// The errors of [`img()`], and a `sizes` attribute that is no string.
pub fn picture(
    rendered: &RenderedImage,
    attributes: &ComponentAttributes,
) -> Result<String, Error> {
    let sizes = match attributes
        .all()
        .get(&"sizes".into())
        .filter(|sizes| !sizes.is_null())
    {
        Some(sizes) => Some(string(sizes)?),
        None => rendered.attribute_str("sizes").map(str::to_owned),
    };

    let mut html = String::from("<picture>");
    for source in &rendered.sources {
        let _ = write!(
            html,
            "<source type=\"{}\" srcset=\"{}\"",
            escape(&source.r#type),
            escape(&source.srcset)
        );
        if let Some(sizes) = &sizes {
            let _ = write!(html, " sizes=\"{}\"", escape(sizes));
        }
        html.push_str(" />");
    }

    Ok(format!("{html}{}</picture>", img(rendered, attributes)?))
}

/// `ImageMarkup::normalizeAttributes($attributes)`.
///
/// # Errors
///
/// `InlineStyle`'s errors for a style it cannot take.
pub fn normalize_attributes(mut attributes: PhpArray) -> Result<PhpArray, Error> {
    let style = attributes
        .get(&"style".into())
        .filter(|style| !style.is_null())
        .cloned();

    match style {
        // ComponentAttributes renders scalars and AttributeValueInterface values, never a raw array.
        Some(style) if is_iterable(&style) => {
            attributes.insert("style", inline_style(&style)?);
        }
        // InlineStyle refuses a plain string; wrap it as a one-element list, which getValue() treats as a pre-formed CSS chunk.
        Some(style) => {
            attributes.insert(
                "style",
                inline_style(&Value::Array(PhpArray::list([style])))?,
            );
        }
        None => {}
    }

    Ok(attributes)
}

/// `is_iterable($value)`.
fn is_iterable(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(object) => object.instance_of("Traversable"),
        _ => false,
    }
}

/// A `string` parameter: PHP's coercion of a scalar or `Stringable`.
fn string(value: &Value) -> Result<String, Error> {
    match value {
        Value::Array(_) => Err(Error::exception(
            "TypeError",
            format!(
                "htmlspecialchars(): Argument #1 ($string) must be of type string, {} given",
                value.debug_type()
            ),
        )),
        other => Ok(other
            .to_php_string()
            .map_or_else(String::new, |s| PhpString::to_string_lossy(&s).into_owned())),
    }
}

/// `htmlspecialchars($value, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8')` of a
/// valid UTF-8 string.
fn escape(value: &str) -> String {
    String::from_utf8_lossy(&htmlspecialchars(value.as_bytes())).into_owned()
}
