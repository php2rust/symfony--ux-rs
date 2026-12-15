//! Small PHP array functions the bundle uses.
//!
//! Upstream: none

use php_value::{Key, PhpArray, Value};

/// `implode('", "', $keys)` over array keys.
pub fn join_keys<'a>(keys: impl IntoIterator<Item = &'a Key>) -> String {
    keys.into_iter()
        .map(key_string)
        .collect::<Vec<_>>()
        .join("\", \"")
}

/// A key as PHP prints it.
pub fn key_string(key: &Key) -> String {
    Value::from(key.clone())
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `array_replace_recursive($base, $replacement)`.
pub fn array_replace_recursive(base: &PhpArray, replacement: &PhpArray) -> PhpArray {
    let mut out = base.clone();
    for (key, value) in replacement.iter() {
        let merged = match (out.get(key), value) {
            (Some(Value::Array(old)), Value::Array(new)) => {
                Value::Array(array_replace_recursive(old, new))
            }
            _ => value.clone(),
        };
        out.insert(key.clone(), merged);
    }
    out
}

/// A scalar as `sprintf('%s', $value)` or a string cast prints it.
pub fn scalar_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}
