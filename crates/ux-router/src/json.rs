//! `json_encode($value, self::JSON_FLAGS)`, the flags `RoutesDumper` and
//! `TypeScriptRoutePrinter` share.
//!
//! Upstream: none

use php_value::Value;
use php_value::json::{
    EncodeFailure, JSON_THROW_ON_ERROR, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE, encode,
};

use crate::error::Error;

/// `JSON_FLAGS`: `JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES |
/// JSON_UNESCAPED_UNICODE`.
const JSON_FLAGS: i64 = JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE;

/// `json_encode($value, self::JSON_FLAGS)`.
///
/// # Errors
///
/// `JsonException` (or what a `jsonSerialize()` throws).
pub fn json_encode(value: &Value) -> Result<String, Error> {
    match encode(value, JSON_FLAGS, 512) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
        Err(EncodeFailure::Json { error, .. }) => {
            Err(Error::new("JsonException", error.message().to_owned()))
        }
        Err(EncodeFailure::Thrown(thrown)) => Err(Error::new(
            &thrown.class,
            String::from_utf8_lossy(thrown.message.as_bytes()).into_owned(),
        )),
    }
}
