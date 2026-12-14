//! PHP's functions the package calls: array functions on [`PhpArray`]s,
//! `json_encode()`, `hash()` and `hash_hmac()`.
//!
//! Upstream: none

use hmac::{Hmac, KeyInit, Mac};
use php_value::{Key, PhpArray, Value, json};
use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// `array_merge($a, $b)`: string keys of `b` replace those of `a`;
/// integer keys are renumbered from 0.
#[must_use]
pub fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                // a fresh array has room for every element
                let _ = merged.push(value.clone());
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

/// `array_diff_key($a, $b)`: the elements of `a` whose key `b` has not.
#[must_use]
pub fn array_diff_key(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut diff = PhpArray::new();
    for (key, value) in a.iter() {
        if !b.contains_key(key) {
            diff.insert(key.clone(), value.clone());
        }
    }
    diff
}

/// `unset($array[$name])`.
pub fn unset(array: &mut PhpArray, name: &str) {
    array.remove(&Key::from(name));
}

/// `$array[$name] = $value`.
pub fn set(array: &mut PhpArray, name: &str, value: impl Into<Value>) {
    array.insert(Key::from(name), value.into());
}

/// `json_encode($value, JSON_THROW_ON_ERROR)`.
///
/// # Errors
///
/// `JsonException` when PHP's encoder fails (invalid UTF-8 for example).
pub fn json_encode(value: &Value) -> Result<String> {
    match json::encode(value, json::JSON_THROW_ON_ERROR, 512) {
        Ok(json::Encoded {
            json: Some(text), ..
        }) => Ok(text),
        Ok(json::Encoded { error, .. }) => Err(json_exception(
            error.map_or("Unknown error", json::JsonError::message),
        )),
        Err(json::EncodeFailure::Json { error, .. }) => Err(json_exception(error.message())),
        Err(json::EncodeFailure::Thrown(thrown)) => Err(thrown.into()),
    }
}

/// A `\JsonException`.
fn json_exception(message: &str) -> Error {
    Error::Thrown {
        class: "JsonException".to_owned(),
        message: message.to_owned(),
    }
}

/// `hash('sha256', $data)`: the lower-case hex digest.
#[must_use]
pub fn sha256(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// `hash_hmac('sha256', $data, $key)`: the lower-case hex digest.
#[must_use]
pub fn hmac_sha256(data: &[u8], key: &[u8]) -> String {
    // HMAC takes a key of any length
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key) else {
        return String::new();
    };
    mac.update(data);
    hex(&mac.finalize().into_bytes())
}

/// `hash_equals($known, $user)`: compares in a time that does not depend
/// on where the strings differ.
#[must_use]
pub fn hash_equals(known: &str, user: &str) -> bool {
    known.len() == user.len()
        && known
            .bytes()
            .zip(user.bytes())
            .fold(0_u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

/// Lower-case hex digits of `bytes`.
fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

/// `array_slice($values, $offset, $length)` of a list (offset and length
/// at least 0): the values, keys dropped.
#[must_use]
pub fn slice<T: Clone>(values: impl IntoIterator<Item = T>, offset: i64, length: i64) -> Vec<T> {
    let offset = usize::try_from(offset).unwrap_or(usize::MAX);
    let length = usize::try_from(length).unwrap_or(usize::MAX);
    values.into_iter().skip(offset).take(length).collect()
}
