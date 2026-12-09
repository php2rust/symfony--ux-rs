//! Port of `Symfony\UX\LiveComponent\Util\JsonUtil` (internal).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/JsonUtil.php

use php_value::json::{EncodeFailure, JSON_THROW_ON_ERROR, encode};
use php_value::{PhpArray, Thrown, Value};

/// `JsonUtil::encodeObject($data)`: `{}` for an empty array, else
/// `json_encode($data, \JSON_THROW_ON_ERROR)`.
///
/// # Errors
///
/// The `\JsonException` of `json_encode()`, or what a `jsonSerialize()`
/// threw.
pub fn encode_object(data: &PhpArray) -> Result<String, Thrown> {
    if data.is_empty() {
        return Ok("{}".to_owned());
    }

    match encode(&Value::Array(data.clone()), JSON_THROW_ON_ERROR, 512) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
        Err(EncodeFailure::Json { error, previous }) => {
            let exception = Thrown::new("JsonException", error.message(), error.code());
            Err(match previous {
                Some(previous) => exception.append_previous(previous),
                None => exception,
            })
        }
        Err(EncodeFailure::Thrown(thrown)) => Err(thrown),
    }
}
