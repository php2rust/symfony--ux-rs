//! The PHP functions that several modules use.
//!
//! Upstream: none

use std::sync::Arc;

pub use php_hash::hash_equals;
use php_hash::{Hasher, Output};
use php_value::json::{decode_assoc, encode};
use php_value::ops::to_int;
use php_value::stream::{self, Resource};
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_filesystem::Filesystem;
use symfony_filesystem::php::{sys_get_temp_dir, tempnam, unlink};
use symfony_mime::fileinfo_mime_type_guesser::FileinfoMimeTypeGuesser;
use symfony_mime::mime_types::MimeTypeGuesser as _;

use crate::exception::{Error, Result};

/// `fopen($filename, $mode)`; `None` is PHP's `false`. A file name that the
/// stream port refuses gives `false` too.
pub fn fopen(filename: &[u8], mode: &str) -> Option<Resource> {
    stream::fopen(filename, mode.as_bytes()).ok().flatten()
}

/// `hash_init($algorithm)`.
pub fn hash_init(algorithm: &str) -> Result<Hasher> {
    Ok(Hasher::new(algorithm.as_bytes())?)
}

/// `hash_final($context)`.
pub fn hash_final(hasher: Hasher) -> String {
    hasher.finalize(Output::Hex).to_string_lossy().into_owned()
}

/// `hash('sha256', $data)`.
pub fn sha256(data: &[u8]) -> String {
    hash(data, "sha256").unwrap_or_default()
}

/// `hash($algorithm, $data)`.
pub fn hash(data: &[u8], algorithm: &str) -> Result<String> {
    let mut hasher = hash_init(algorithm)?;
    hasher.update(data);
    Ok(hash_final(hasher))
}

/// `(int) $string`.
pub fn intval(string: &[u8]) -> i64 {
    to_int(&Value::string(string.to_vec()))
}

/// `$array[$key] ?? null`.
pub fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key)).filter(|value| !value.is_null())
}

/// `is_string($array[$key] ?? null) ? $array[$key] : null`.
pub fn get_string<'a>(array: &'a PhpArray, key: &str) -> Option<&'a PhpString> {
    match get(array, key) {
        Some(Value::String(string)) => Some(string),
        _ => None,
    }
}

/// As [`get_string()`], for an identifier.
pub fn get_text(array: &PhpArray, key: &str) -> Option<String> {
    get_string(array, key).map(|string| string.to_string_lossy().into_owned())
}

/// `is_int($array[$key] ?? null) ? $array[$key] : null`.
pub fn get_int(array: &PhpArray, key: &str) -> Option<i64> {
    match get(array, key) {
        Some(Value::Int(int)) => Some(*int),
        _ => None,
    }
}

/// `json_encode($array, JSON_THROW_ON_ERROR)`.
pub fn json_encode(array: &PhpArray) -> Result<Vec<u8>> {
    let encoded = encode(&Value::Array(array.clone()), 0, 512)
        .map_err(|_| Error::thrown("JsonException", "Type is not supported"))?;
    match encoded.error {
        Some(error) => Err(Error::json(error)),
        None => Ok(encoded.json.unwrap_or_default().as_bytes().to_vec()),
    }
}

/// `json_decode($json, true, 512, JSON_THROW_ON_ERROR)`.
pub fn json_decode(json: &[u8]) -> Result<Value> {
    decode_assoc(json, 512, false).map_err(Error::json)
}

/// `?string` as a value.
pub fn nullable(string: Option<&str>) -> Value {
    string.map_or(Value::Null, Value::from)
}

/// `(new \finfo(FILEINFO_MIME_TYPE))->buffer($data)`; `None` is PHP's
/// `false`. The port of the detection reads files, so the data goes through
/// a temporary one.
pub fn detect_mime_type(data: &[u8]) -> Result<Option<String>> {
    let Some(path) = tempnam(&sys_get_temp_dir(), b"ux-upload-").value else {
        return Err(Error::storage("Cannot create a temporary file."));
    };
    let detected = Filesystem
        .dump_file(&path, data)
        .map_err(Error::from)
        .and_then(|()| {
            FileinfoMimeTypeGuesser
                .guess_mime_type(&path)
                .map_err(|error| Error::Other(Arc::new(error)))
        });
    unlink(&path);
    detected
}
