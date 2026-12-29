//! Reads PHP arrays as upstream's `$array['key'] ?? null` does.
//!
//! Upstream: none

use std::cmp::Ordering;

use php_value::json::{JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE, decode_assoc, encode};
use php_value::numeric::float_to_string;
use php_value::{Key, PhpArray, Value};
use twox_hash::XxHash3_128;

use crate::engine::js_value;
use crate::exception::Error;

/// `$array[$key] ?? null`.
pub fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key)).filter(|value| !value.is_null())
}

/// `$array[$key] ?? null`, when it is an array.
pub fn get_array<'a>(array: &'a PhpArray, key: &str) -> Option<&'a PhpArray> {
    get(array, key).and_then(Value::as_array)
}

/// `$array[$key] ?? null`, when it is a string.
pub fn get_text<'a>(array: &'a PhpArray, key: &str) -> Result<Option<&'a str>, Error> {
    get(array, key)
        .and_then(Value::as_string)
        .map(|s| js_value::text(s.as_bytes()))
        .transpose()
}

/// `$array[$a][$b] ?? []`, as an array.
pub fn path_array(array: &PhpArray, path: [&str; 2]) -> PhpArray {
    get_array(array, path[0])
        .and_then(|array| get_array(array, path[1]))
        .cloned()
        .unwrap_or_default()
}

/// `(array) $value`, each item as a string.
pub fn texts(value: Option<&Value>) -> Result<Vec<String>, Error> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(array)) => array.values().map(js_value::to_string).collect(),
        Some(value) => Ok(vec![js_value::to_string(value)?]),
    }
}

/// `[...$array]` that is not empty, `array_is_list()`.
pub fn is_filled_list(array: &PhpArray) -> bool {
    !array.is_empty() && array.is_list()
}

/// A PHP list of strings.
pub fn text_list<T: AsRef<str>>(texts: impl IntoIterator<Item = T>) -> PhpArray {
    PhpArray::list(texts.into_iter().map(|text| Value::from(text.as_ref())))
}

/// `json_decode($json, true, flags: \JSON_THROW_ON_ERROR)` of a file of the
/// package, which is a JSON object.
pub fn resource(json: &str) -> PhpArray {
    match decode_assoc(json.as_bytes(), 512, false) {
        Ok(Value::Array(array)) => array,
        _ => PhpArray::new(),
    }
}

/// `ucfirst()`.
pub fn ucfirst(text: &str) -> String {
    let mut text = text.to_owned();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}

/// `array_replace_recursive($array, $replacement)`.
pub fn array_replace_recursive(array: &mut PhpArray, replacement: &PhpArray) {
    for (key, value) in replacement {
        if let Value::Array(new) = value
            && let Some(Value::Array(old)) = array.get_mut(key)
        {
            array_replace_recursive(old, new);
        } else {
            array.insert(key.clone(), value.clone());
        }
    }
}

/// `usort()`: PHP's own algorithm, because upstream compares media queries
/// with a function that is not a total order, and the result then depends
/// on the algorithm.
pub fn usort<T: Copy>(items: &mut [T], mut compare: impl FnMut(&T, &T) -> Ordering) {
    let mut indexed: Vec<(usize, T)> = items.iter().copied().enumerate().collect();
    php_intl::zend_sort(&mut indexed, |(index_a, a), (index_b, b)| {
        compare(a, b).then_with(|| index_a.cmp(index_b))
    });
    for (item, (_, sorted)) in items.iter_mut().zip(indexed) {
        *item = sorted;
    }
}

/// `strval()` of a scalar.
pub fn strval(value: &Value) -> Result<String, Error> {
    Ok(match value {
        Value::Bool(b) => if *b { "1" } else { "" }.to_owned(),
        Value::Null => String::new(),
        Value::Float(f) => float_to_string(*f),
        value => js_value::to_string(value)?,
    })
}

/// `json_encode($value)` in a message, `""` where PHP gives `false`.
pub fn json_encode(value: &Value) -> String {
    encode(value, 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// `json_encode($value, \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE)`.
pub fn json_encode_unescaped(value: &Value) -> String {
    encode(value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// `hash('xxh128', $data)`.
pub fn xxh128(data: &[u8]) -> String {
    format!("{:032x}", XxHash3_128::oneshot(data))
}
