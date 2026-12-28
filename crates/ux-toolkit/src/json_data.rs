//! Reading the decoded JSON of a manifest the way the PHP code does:
//! `json_decode($json, true, flags: JSON_THROW_ON_ERROR)`, `$data[$key] ??
//! ...`, and the coercion of a value passed to a `string` parameter (the
//! Toolkit's files do not declare `strict_types`).
//!
//! Upstream: none

use php_value::json::decode_assoc;
use php_value::{Key, PhpArray, Value};

use crate::exception::{Error, ErrorClass, Result};

/// `json_decode($json, true, flags: JSON_THROW_ON_ERROR)`: the decoded
/// value; an `\JsonException` for malformed JSON.
pub fn decode(json: &str) -> Result<Value> {
    decode_assoc(json.as_bytes(), 512, false).map_err(Error::json)
}

/// `$data[$key] ?? null` for a decoded value: `None` when `$data` is not
/// an array, or the key is missing or `null`.
pub fn get<'a>(data: &'a Value, key: &str) -> Option<&'a Value> {
    match data {
        Value::Array(array) => array
            .get(&Key::from(key))
            .filter(|v| !matches!(v, Value::Null)),
        _ => None,
    }
}

/// The value passed to a `string` parameter: a scalar as its string form
/// (PHP's coercion without `strict_types`), else a `\TypeError` naming the
/// parameter (`$function(): Argument #$n ($name)`).
pub fn string_argument(value: &Value, function: &str, n: usize, name: &str) -> Result<String> {
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => value
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned())
            .ok_or_else(|| type_error(value, function, n, name, "string")),
        _ => Err(type_error(value, function, n, name, "string")),
    }
}

/// The value passed to an `array` parameter, else a `\TypeError`.
pub fn array_argument<'a>(
    value: &'a Value,
    function: &str,
    n: usize,
    name: &str,
) -> Result<&'a PhpArray> {
    match value {
        Value::Array(array) => Ok(array),
        _ => Err(type_error(value, function, n, name, "array")),
    }
}

/// The value passed to a `?array` parameter (`null` for a missing one).
pub fn optional_array_argument<'a>(
    value: Option<&'a Value>,
    function: &str,
    n: usize,
    name: &str,
) -> Result<Option<&'a PhpArray>> {
    value
        .map(|value| array_argument(value, function, n, name))
        .transpose()
}

/// The value passed to the `array $copyFiles` parameter of a manifest:
/// sources to destinations, in order (none for a missing value).
pub fn copy_files_argument(
    value: Option<&Value>,
    function: &str,
    n: usize,
) -> Result<Vec<(String, String)>> {
    let Some(array) = optional_array_argument(value, function, n, "copyFiles")? else {
        return Ok(Vec::new());
    };
    array
        .iter()
        .map(|(source, destination)| {
            let destination = string_argument(
                destination,
                "Symfony\\UX\\Toolkit\\Assert::pathHasNoControlCharacters",
                1,
                "path",
            )?;
            Ok((key_string(source), destination))
        })
        .collect()
}

/// A key of a decoded object as PHP sees it (a numeric key is an int).
pub fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

fn type_error(value: &Value, function: &str, n: usize, name: &str, r#type: &str) -> Error {
    Error::new(
        ErrorClass::Type,
        format!(
            "{function}(): Argument #{n} (${name}) must be of type {type}, {} given",
            value.debug_type(),
            r#type = r#type
        ),
    )
}
