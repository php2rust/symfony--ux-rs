//! `CursorValuesTrait`: cursor value extraction and tuple comparison.
//!
//! A cursor is an opaque token wrapping the boundary values of a page and
//! the direction it points to: "next" cursors hold the values of the last
//! item of a page, "prev" cursors hold the values of its first item.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Adapter/CursorValuesTrait.php

use std::collections::HashSet;

use php_value::datetime::{DateTime, DateTimeImmutable, TimeZone};
use php_value::ops::spaceship;
use php_value::{Key, Object, PhpArray, PhpString, Value};

use crate::php::json_encode;
use crate::{Error, Result};

/// `AbstractUid::class`.
const ABSTRACT_UID: &str = "Symfony\\Component\\Uid\\AbstractUid";

/// `extractCursorValues($item, $fields)`.
///
/// # Errors
///
/// `RuntimeException` when a field cannot be read or its value is null or
/// not a scalar or date.
pub fn extract_cursor_values<S: AsRef<str>>(item: &Value, fields: &[S]) -> Result<Vec<Value>> {
    fields
        .iter()
        .map(|field| extract_single_cursor_value(item, field.as_ref(), false))
        .collect()
}

/// `ucfirst($field)`.
fn ucfirst(field: &str) -> String {
    let mut chars = field.chars();
    chars.next().map_or_else(String::new, |first| {
        let mut upper = first.to_ascii_uppercase().to_string();
        upper.push_str(chars.as_str());
        upper
    })
}

/// `extractSingleCursorValue($item, $field, $nullable)`.
///
/// # Errors
///
/// As [`extract_cursor_values`]; a null value is allowed when `nullable`.
pub fn extract_single_cursor_value(item: &Value, field: &str, nullable: bool) -> Result<Value> {
    if let Value::Object(object) = item {
        let methods = object.methods();
        for prefix in ["get", "is"] {
            let getter = format!("{prefix}{}", ucfirst(field));
            if methods.iter().any(|m| m.eq_ignore_ascii_case(&getter)) {
                let value = match object.call_method(&getter, &[]) {
                    Some(result) => result?,
                    None => Value::Null,
                };
                return normalize_cursor_value(&value, nullable);
            }
        }
        if let Some(value) = object.properties().get(&Key::from(field)) {
            return normalize_cursor_value(value, nullable);
        }
    }
    if let Value::Array(array) = item
        && let Some(value) = array.get(&Key::from(field))
    {
        return normalize_cursor_value(value, nullable);
    }
    if matches!(
        item,
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    ) && field == "id"
    {
        return normalize_cursor_value(item, nullable);
    }
    Err(Error::runtime(format!(
        "Cannot extract cursor field \"{field}\" from item of type \"{}\".",
        item.debug_type()
    )))
}

/// `normalizeCursorValue($value, $nullable)`: booleans become 0 or 1,
/// dates their UTC time with microseconds, Symfony UIDs their string.
///
/// # Errors
///
/// `RuntimeException` for null (unless `nullable`) and for a value that is
/// not a scalar, a date or a UID.
pub fn normalize_cursor_value(value: &Value, nullable: bool) -> Result<Value> {
    match value {
        Value::Null if nullable => Ok(Value::Null),
        Value::Null => Err(Error::runtime("Cursor values must be non-null.")),
        Value::Bool(b) => Ok(Value::Int(i64::from(*b))),
        Value::Int(_) | Value::String(_) | Value::Float(_) => Ok(value.clone()),
        Value::Object(object) => {
            let date = object
                .downcast_ref::<DateTimeImmutable>()
                .cloned()
                .or_else(|| object.downcast_ref::<DateTime>().map(DateTime::get));
            if let Some(date) = date {
                return Ok(Value::from(
                    date.set_timezone(TimeZone::Utc)
                        .format("Y-m-d\\TH:i:s.u\\Z")
                        .as_str(),
                ));
            }
            uid_string(object)
                .map(Value::String)
                .ok_or_else(|| unsupported(value))
        }
        _ => Err(unsupported(value)),
    }
}

/// `(string) $object` of an `AbstractUid`, or `None` for another object.
pub fn uid_string(object: &Object) -> Option<PhpString> {
    object
        .instance_of(ABSTRACT_UID)
        .then(|| object.to_php_string())
        .flatten()
}

/// The error for a value that is not a scalar, a date or a UID.
fn unsupported(value: &Value) -> Error {
    Error::runtime(format!(
        "Cursor values must be scalar, \\DateTimeInterface or a Symfony UID, got \"{}\".",
        value.debug_type()
    ))
}

/// `assertUniqueTuples($tuples)`.
///
/// # Errors
///
/// `InvalidArgumentException` when two tuples are the same.
pub fn assert_unique_tuples(tuples: &[Vec<Value>]) -> Result<()> {
    let mut seen = HashSet::new();
    for tuple in tuples {
        let key = json_encode(&Value::Array(PhpArray::list(tuple.iter().cloned())))?;
        if !seen.insert(key) {
            return Err(Error::invalid_argument(
                "Cursor order is not total: duplicate cursor tuples were found. Add a unique tie-breaker field.",
            ));
        }
    }
    Ok(())
}

/// `compareTuples($a, $b)`: lexicographic comparison with `<=>`.
pub fn compare_tuples(a: &[Value], b: &[Value]) -> i64 {
    for (i, value) in a.iter().enumerate() {
        let comparison = spaceship(value, b.get(i).unwrap_or(&Value::Null));
        if comparison != 0 {
            return comparison;
        }
    }
    0
}
