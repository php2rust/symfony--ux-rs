//! The value of a Twig constant as a PHP value, and back.
//!
//! Upstream: none

use php_value::{PhpArray, PhpString, Value};
use twig::{Attr, Key};

/// The PHP value of an attribute; `None` for a callable or a node.
pub fn to_value(attribute: &Attr) -> Option<Value> {
    Some(match attribute {
        Attr::Null => Value::Null,
        Attr::Bool(value) => Value::Bool(*value),
        Attr::Int(value) => Value::Int(*value),
        Attr::Float(value) => Value::Float(*value),
        Attr::Str(value) => Value::String(PhpString::from(value.clone())),
        Attr::Array(items) => {
            let mut array = PhpArray::new();
            for (key, value) in items {
                array.insert(to_key(key), to_value(value)?);
            }
            Value::Array(array)
        }
        Attr::Callable(_) | Attr::Node(_) => return None,
    })
}

/// The key of a node, or of an array attribute, as a PHP array key.
fn to_key(key: &Key) -> php_value::Key {
    match key {
        Key::Int(key) => php_value::Key::Int(*key),
        Key::Str(key) => php_value::Key::from_bytes(key),
    }
}

/// The attribute that holds a PHP value. An object never is a constant of
/// a template, so it is null.
pub fn to_attribute(value: &Value) -> Attr {
    match value {
        Value::Bool(value) => Attr::Bool(*value),
        Value::Int(value) => Attr::Int(*value),
        Value::Float(value) => Attr::Float(*value),
        Value::String(value) => Attr::Str(value.as_bytes().to_vec()),
        Value::Array(array) => Attr::Array(
            array
                .iter()
                .map(|(key, value)| (from_key(key), to_attribute(value)))
                .collect(),
        ),
        _ => Attr::Null,
    }
}

/// The Twig key of a PHP array key.
pub fn from_key(key: &php_value::Key) -> Key {
    match key {
        php_value::Key::Int(key) => Key::Int(*key),
        php_value::Key::Str(key) => Key::from_bytes(key.as_bytes()),
    }
}
