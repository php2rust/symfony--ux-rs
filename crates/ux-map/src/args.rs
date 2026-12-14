//! `new self(...$array)` and the other calls with an array of arguments.
//!
//! The calls the package makes with an array of arguments from outside
//! (`fromArray()`): the arguments bound to the parameters (named and positional), then each one coerced to
//! its declared type as PHP does without `strict_types`, with PHP's
//! errors and messages.
//!
//! Upstream: none

use php_value::args::{Parameter, bind};
use php_value::reflection::types::{Mismatch, Scope, Type, coerce};
use php_value::{PhpArray, PhpString, Value};

use crate::error::Error;

/// The type of a parameter that the caller has already converted to a
/// Rust value (an object `fromArray()` made): it is not checked here.
pub const CONVERTED: &str = "";

/// A declared parameter: its name (without `$`), its type and its
/// default value (`None` when it is required).
#[derive(Debug, Clone)]
pub struct Param {
    /// The name, without `$`.
    pub name: &'static str,
    /// The declared type (`?string`, `float`...), or [`CONVERTED`].
    pub ty: &'static str,
    /// The default value; `None` for a required parameter.
    pub default: Option<Value>,
}

impl Param {
    /// A required parameter.
    #[must_use]
    pub const fn required(name: &'static str, ty: &'static str) -> Self {
        Self {
            name,
            ty,
            default: None,
        }
    }

    /// An optional parameter.
    #[must_use]
    pub const fn optional(name: &'static str, ty: &'static str, default: Value) -> Self {
        Self {
            name,
            ty,
            default: Some(default),
        }
    }
}

/// The values `function` (`Class::method`) receives for
/// `...$arguments`, one per parameter, coerced to their types.
///
/// # Errors
///
/// PHP's `Error` and `ArgumentCountError` of the binding, and the
/// `TypeError` of a value that does not fit its parameter's type.
pub fn call(function: &str, params: &[Param], arguments: &PhpArray) -> Result<Vec<Value>, Error> {
    let declared: Vec<Parameter> = params
        .iter()
        .map(|p| {
            p.default.as_ref().map_or_else(
                || Parameter::required(p.name),
                |default| Parameter::optional(p.name, default.clone()),
            )
        })
        .collect();
    let values = bind(function, &declared, arguments)?;
    values
        .into_iter()
        .enumerate()
        .map(|(index, value)| match params.get(index) {
            Some(param) if param.ty != CONVERTED => {
                typed(function, index + 1, param.name, param.ty, &value)
            }
            _ => Ok(value),
        })
        .collect()
}

/// `$value` passed as argument `position` (`$name`, of type `ty`) of
/// `function`.
///
/// # Errors
///
/// PHP's `TypeError` when the value does not fit the type.
///
/// # Panics
///
/// When `ty` is not a type (a bug of the caller, which passes literals).
pub fn typed(
    function: &str,
    position: usize,
    name: &str,
    ty: &str,
    value: &Value,
) -> Result<Value, Error> {
    #[expect(clippy::expect_used, reason = "the types are literals of this crate")]
    let parsed = Type::parse(ty).expect("a PHP type");
    let class = function.split("::").next().unwrap_or(function);
    let scope = Scope {
        declaring_class: class,
        parent_class: None,
        called_class: class,
    };
    match coerce(&parsed, value, scope) {
        Ok(value) => Ok(value),
        Err(Ok(thrown)) => Err(thrown.into()),
        Err(Err(Mismatch)) => Err(type_error(function, position, name, ty, value)),
    }
}

/// PHP's `TypeError` for argument `position` (`$name`) of `function`.
#[must_use]
pub fn type_error(function: &str, position: usize, name: &str, ty: &str, value: &Value) -> Error {
    Error::new(
        "TypeError",
        format!(
            "{function}(): Argument #{position} (${name}) must be of type {ty}, {} given",
            value.value_name()
        ),
    )
}

/// `$value` as argument `position` (`array $name`) of `function`.
///
/// # Errors
///
/// PHP's `TypeError` when it is not an array.
pub fn array<'a>(
    function: &str,
    position: usize,
    name: &str,
    value: &'a Value,
) -> Result<&'a PhpArray, Error> {
    match value {
        Value::Array(array) => Ok(array),
        other => Err(type_error(function, position, name, "array", other)),
    }
}

/// The float of a value `typed()` coerced to `float` or `?float`.
#[must_use]
pub const fn float(value: &Value) -> Option<f64> {
    match value {
        Value::Float(f) => Some(*f),
        _ => None,
    }
}

/// The string of a value `typed()` coerced to `string` or `?string`.
#[must_use]
pub fn string(value: &Value) -> Option<PhpString> {
    match value {
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// The array of a value `typed()` coerced to `array`.
#[must_use]
pub fn array_value(value: &Value) -> PhpArray {
    match value {
        Value::Array(a) => a.clone(),
        _ => PhpArray::new(),
    }
}

/// `isset($array[$key])`.
#[must_use]
pub fn isset(array: &PhpArray, key: &str) -> bool {
    array
        .get(&php_value::Key::from(key))
        .is_some_and(|v| !v.is_null())
}

/// `$array[$key]`, null when it is not set.
#[must_use]
pub fn get(array: &PhpArray, key: &str) -> Value {
    array
        .get(&php_value::Key::from(key))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `$value ?? null` as a PHP value.
pub fn nullable<T: Into<Value>>(value: Option<T>) -> Value {
    value.map_or(Value::Null, Into::into)
}
