//! Port of the value transforms of `Symfony\UX\Css\Engine\Tokens`: what a
//! token's value may be, and how a composite value becomes text.
//!
//! Upstream: symfony/ux-css src/Engine/Tokens.php

use php_value::{PhpArray, Value};

use crate::engine::{js_value, svg_data_uri};
use crate::exception::Error;
use crate::{php, preg};

/// `LENGTH_UNIT`.
const LENGTH_UNIT: &str = "/^[+-]?[0-9]*.?[0-9]+(?:[eE][+-]?[0-9]+)?(?:cm|mm|Q|in|pc|pt|px|em|ex|ch|rem|lh|rlh|vw|vh|vmin|vmax|vb|vi|svw|svh|lvw|lvh|dvw|dvh|cqw|cqh|cqi|cqb|cqmin|cqmax|%)$/";

/// `$value[$key]` as text, `""` when it is not a string.
fn string<'a>(value: &'a PhpArray, key: &str) -> Result<&'a str, Error> {
    Ok(php::get_text(value, key)?.unwrap_or_default())
}

/// `\is_string($value[$key] ?? null)`.
fn is_string(value: &PhpArray, key: &str) -> bool {
    matches!(php::get(value, key), Some(Value::String(_)))
}

/// `\is_int($value[$key] ?? null) || \is_float($value[$key] ?? null)`.
fn is_number(value: &PhpArray, key: &str) -> bool {
    matches!(php::get(value, key), Some(Value::Int(_) | Value::Float(_)))
}

/// `transformCategoryValue()`.
pub(super) fn transform_category_value(
    value: &Value,
    category: Option<&str>,
) -> Result<Value, Error> {
    let list = value.as_array().filter(|array| array.is_list());
    match (category, list) {
        (Some("shadows"), _) => transform_shadow(value),
        (Some("gradients"), _) => transform_gradient(value),
        (Some("fonts"), Some(list)) => Ok(Value::from(join(list, ", ")?)),
        (Some("easings"), Some(list)) => {
            Ok(Value::from(format!("cubic-bezier({})", join(list, ", ")?)))
        }
        (Some("borders"), _) => transform_border(value),
        (Some("assets"), _) => transform_asset(value),
        _ => Ok(value.clone()),
    }
}

/// `transformShadow()`.
fn transform_shadow(value: &Value) -> Result<Value, Error> {
    let shadow = match value {
        Value::Array(list) if list.is_list() => {
            let shadows = list
                .values()
                .map(transform_shadow)
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Value::from(join(&PhpArray::list(shadows), ", ")?));
        }
        Value::Array(shadow) if is_composite_shadow(shadow) => shadow,
        value => return Ok(value.clone()),
    };
    let mut parts = Vec::new();
    if php::get(shadow, "inset").is_some_and(Value::is_truthy) {
        parts.push("inset ".to_owned());
    }
    for key in ["offsetX", "offsetY", "blur", "spread"] {
        parts.push(match php::get(shadow, key) {
            Some(Value::String(length)) => js_value::text(length.as_bytes())?.to_owned(),
            Some(length) => js_value::to_string(length)? + "px",
            None => String::new(),
        });
    }
    parts.push(string(shadow, "color")?.to_owned());
    parts.retain(|part| !part.is_empty());
    Ok(Value::from(parts.join(" ")))
}

/// `transformGradient()`.
fn transform_gradient(value: &Value) -> Result<Value, Error> {
    let gradient = match value {
        Value::Array(gradient) if is_composite_gradient(gradient) => gradient,
        value => return Ok(value.clone()),
    };
    let mut text = format!(
        "{}-gradient({}",
        string(gradient, "type")?,
        string(gradient, "placement")?
    );
    let stops = php::get_array(gradient, "stops").filter(|stops| !stops.is_empty());
    if stops.is_none() {
        text.push_str(", ");
    }
    for stop in stops.into_iter().flat_map(PhpArray::values) {
        text.push_str(", ");
        match stop {
            Value::Array(stop) => {
                let position = php::get(stop, "position").unwrap_or(&Value::Null);
                text.push_str(string(stop, "color")?);
                text.push(' ');
                text.push_str(&js_value::to_string(position)?);
                text.push_str("px");
            }
            stop => text.push_str(&js_value::to_string(stop)?),
        }
    }
    text.push(')');
    Ok(Value::from(text))
}

/// `transformBorder()`.
fn transform_border(value: &Value) -> Result<Value, Error> {
    let border = match value {
        Value::Array(border) if is_composite_border(border) => border,
        value => return Ok(value.clone()),
    };
    let width = php::get(border, "width").unwrap_or(&Value::Null);
    let mut text = js_value::to_string(width)?;
    let has_unit = matches!(width, Value::String(_))
        && (preg::is_match(LENGTH_UNIT, &text) || preg::is_match(r"/\{[^}]*\}/", &text));
    if !has_unit {
        text.push_str("px");
    }
    Ok(Value::from(format!(
        "{text} {} {}",
        string(border, "style")?,
        string(border, "color")?
    )))
}

/// `transformAsset()`.
fn transform_asset(value: &Value) -> Result<Value, Error> {
    if matches!(value, Value::String(_)) {
        return Ok(value.clone());
    }
    if let Value::Array(asset) = value
        && is_string(asset, "value")
    {
        let content = string(asset, "value")?;
        match string(asset, "type")? {
            "url" => return Ok(Value::from(format!("url(\"{content}\")"))),
            "svg" => {
                let uri = svg_data_uri::encode(content);
                return Ok(Value::from(format!("url(\"{uri}\")")));
            }
            _ => {}
        }
    }
    Err(Error::InvalidArgument(format!(
        "Invalid asset token: \"{}\"",
        php::json_encode(value)
    )))
}

/// `join()`.
fn join(values: &PhpArray, separator: &str) -> Result<String, Error> {
    let texts = values
        .values()
        .map(|value| match value {
            Value::Null => Ok(String::new()),
            value if value.is_scalar() => js_value::to_string(value),
            value => Err(Error::InvalidArgument(format!(
                "Cannot join \"{}\" in a token value.",
                php::json_encode(value)
            ))),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(texts.join(separator))
}

/// `isComposite()`: port of `isCompositeTokenValue()`
/// (packages/token-dictionary/src/is-composite.ts).
#[must_use]
pub fn is_composite(value: &Value) -> bool {
    value.as_array().is_some_and(|value| {
        value.is_list()
            || is_composite_gradient(value)
            || is_composite_shadow(value)
            || is_composite_border(value)
            || is_composite_asset(value)
    })
}

/// `isCompositeShadow()`.
fn is_composite_shadow(value: &PhpArray) -> bool {
    ["offsetX", "offsetY", "blur", "spread"]
        .iter()
        .all(|key| is_string(value, key) || is_number(value, key))
        && is_string(value, "color")
        && matches!(value.get(&"inset".into()), None | Some(Value::Bool(_)))
}

/// `isCompositeGradient()`.
fn is_composite_gradient(value: &PhpArray) -> bool {
    let Some(stops) = php::get_array(value, "stops").filter(|stops| stops.is_list()) else {
        return false;
    };
    let is_text = |stop: &Value| matches!(stop, Value::String(_));
    let is_positioned = |stop: &Value| {
        stop.as_array()
            .is_some_and(|stop| is_string(stop, "color") && is_number(stop, "position"))
    };
    is_string(value, "type")
        && is_string(value, "placement")
        && (stops.values().all(is_text) || stops.values().all(is_positioned))
}

/// `isCompositeBorder()`.
fn is_composite_border(value: &PhpArray) -> bool {
    is_string(value, "color")
        && is_string(value, "style")
        && (is_string(value, "width") || is_number(value, "width"))
}

/// `isCompositeAsset()`.
fn is_composite_asset(value: &PhpArray) -> bool {
    is_string(value, "value")
        && matches!(php::get(value, "type"), Some(Value::String(kind)) if *kind == "url" || *kind == "svg")
}

/// Whether an array is a token: `isToken` of `walkTokens()`.
pub(super) fn is_token(value: &PhpArray) -> bool {
    !value.is_list() && value.contains_key(&"value".into())
}

/// `walkTokens()` and `walkLeaves()`: port of `walkObject()`: each value
/// that is not an array, or that stops the walk, with its path.
pub(super) fn walk<'a>(
    values: &'a PhpArray,
    path: &mut Vec<String>,
    stops: &dyn Fn(&PhpArray) -> bool,
    leaves: &mut Vec<(Vec<String>, &'a Value)>,
) -> Result<(), Error> {
    for (key, value) in values {
        path.push(js_value::key_text(key)?.into_owned());
        match value {
            Value::Array(nested) if !stops(nested) => walk(nested, path, stops, leaves)?,
            value => leaves.push((path.clone(), value)),
        }
        path.pop();
    }
    Ok(())
}

/// `mapConditions()`.
pub(super) fn map_conditions(
    conditions: &Value,
    callback: &dyn Fn(&Value) -> Result<Value, Error>,
) -> Result<Value, Error> {
    match conditions {
        Value::Array(nested) if nested.is_empty() => Ok(conditions.clone()),
        Value::Array(nested) if !is_composite(conditions) => {
            let mut mapped = PhpArray::new();
            for (key, condition) in nested {
                mapped.insert(key.clone(), map_conditions(condition, callback)?);
            }
            Ok(Value::Array(mapped))
        }
        _ => callback(conditions),
    }
}

/// `assertToken()`.
pub(super) fn assert_token(token: &Value) -> Result<&PhpArray, Error> {
    token
        .as_array()
        .filter(|token| token.contains_key(&"value".into()))
        .ok_or_else(|| {
            Error::InvalidArgument(format!(
                "Invalid token format: \"{}\"",
                php::json_encode(token)
            ))
        })
}
