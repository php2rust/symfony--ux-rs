//! `CursorCodecInterface` and `CursorCodec`: signed, versioned cursor
//! tokens bound to a cursor order and a context.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Cursor/CursorCodec.php src/Cursor/CursorCodecInterface.php

use std::fmt;

use php_value::json::decode_assoc;
use php_value::{Key, PhpArray, Value, base64};

use crate::php::{hash_equals, hmac_sha256, json_encode, sha256};
use crate::{Error, Result};

/// The longest token, in bytes.
const MAX_TOKEN_LENGTH: usize = 4096;

/// The most values a cursor holds.
const MAX_VALUES: usize = 16;

/// What `decode()` gives: `['values' => ..., 'forward' => ...]`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedCursor {
    /// `values`.
    pub values: Vec<Value>,
    /// `forward`.
    pub forward: bool,
}

/// `CursorCodecInterface::class`.
pub const CURSOR_CODEC_INTERFACE: &str = "Symfony\\UX\\Pagination\\Cursor\\CursorCodecInterface";

/// `CursorCodecInterface`.
pub trait CursorCodecInterface: fmt::Debug + Send + Sync {
    /// `encode($values, $pointsForward, $orderFingerprint, $context)`.
    fn encode(
        &self,
        values: &[Value],
        points_forward: bool,
        order_fingerprint: &str,
        context: &str,
    ) -> Result<String>;

    /// `decode($cursor, $orderFingerprint, $context)`.
    fn decode(&self, cursor: &str, order_fingerprint: &str, context: &str)
    -> Result<DecodedCursor>;
}

/// `CursorCodec`.
#[derive(Clone)]
pub struct CursorCodec {
    secret: String,
}

impl fmt::Debug for CursorCodec {
    /// The secret is a `#[\SensitiveParameter]`: never shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CursorCodec")
            .field("secret", &"Object(SensitiveParameterValue)")
            .finish()
    }
}

impl CursorCodec {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Cursor\\CursorCodec";

    /// `new CursorCodec($secret)`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` for an empty secret.
    pub fn new(secret: impl Into<String>) -> Result<Self> {
        let secret = secret.into();
        if secret.is_empty() {
            return Err(Error::runtime(
                "Cursor pagination requires a non-empty \"ux_pagination.cursor.secret\" or \"kernel.secret\".",
            ));
        }
        Ok(Self { secret })
    }

    /// `validateValues()`: the values as a list, each an int, a string, a
    /// finite float or null.
    fn validate_values(values: &[&Value]) -> Result<Vec<Value>> {
        if values.len() > MAX_VALUES {
            return Err(Error::invalid_argument(format!(
                "Cursor pagination supports at most {MAX_VALUES} ordered values."
            )));
        }
        values
            .iter()
            .map(|&value| match value {
                Value::Float(f) if !f.is_finite() => Err(Error::invalid_argument(
                    "Cursor float values must be finite.",
                )),
                Value::Null | Value::Int(_) | Value::String(_) | Value::Float(_) => {
                    Ok(value.clone())
                }
                _ => Err(Error::invalid_argument("Invalid cursor value.")),
            })
            .collect()
    }

    /// `base64UrlEncode()`.
    fn base64_url_encode(value: &[u8]) -> String {
        base64::encode(value)
            .chars()
            .filter(|&c| c != '=')
            .map(|c| match c {
                '+' => '-',
                '/' => '_',
                other => other,
            })
            .collect()
    }

    /// `base64UrlDecode()`.
    fn base64_url_decode(value: &str) -> Result<Vec<u8>> {
        let standard: Vec<u8> = value
            .bytes()
            .map(|b| match b {
                b'-' => b'+',
                b'_' => b'/',
                other => other,
            })
            .collect();
        base64::decode_strict(&standard).ok_or_else(invalid_value)
    }
}

/// `InvalidArgumentException('Invalid cursor value.')`.
fn invalid_value() -> Error {
    Error::invalid_argument("Invalid cursor value.")
}

/// The string at `key` of `array`, if it is a string.
fn string_at<'a>(array: &'a PhpArray, key: &str) -> Option<&'a [u8]> {
    match array.get(&Key::from(key)) {
        Some(Value::String(s)) => Some(s.as_bytes()),
        _ => None,
    }
}

impl CursorCodecInterface for CursorCodec {
    fn encode(
        &self,
        values: &[Value],
        points_forward: bool,
        order_fingerprint: &str,
        context: &str,
    ) -> Result<String> {
        let values = Self::validate_values(&values.iter().collect::<Vec<_>>())?;
        let mut payload = PhpArray::new();
        payload.insert("version", Value::Int(1));
        payload.insert(
            "direction",
            Value::from(if points_forward { "next" } else { "prev" }),
        );
        payload.insert("order", Value::from(order_fingerprint));
        payload.insert("context", Value::from(sha256(context.as_bytes()).as_str()));
        payload.insert("values", Value::Array(PhpArray::list(values)));
        let payload = Value::Array(payload);
        let json = json_encode(&payload)?;
        let signature = hmac_sha256(json.as_bytes(), self.secret.as_bytes());
        let mut data = PhpArray::new();
        data.insert("payload", payload);
        data.insert("signature", Value::from(signature.as_str()));
        let token = Self::base64_url_encode(json_encode(&Value::Array(data))?.as_bytes());
        if token.len() > MAX_TOKEN_LENGTH {
            return Err(Error::invalid_argument(format!(
                "The cursor payload is too large to encode safely (maximum token length: {MAX_TOKEN_LENGTH} bytes). Use shorter cursor fields."
            )));
        }
        Ok(token)
    }

    fn decode(
        &self,
        cursor: &str,
        order_fingerprint: &str,
        context: &str,
    ) -> Result<DecodedCursor> {
        if cursor.is_empty() || cursor.len() > MAX_TOKEN_LENGTH {
            return Err(invalid_value());
        }
        let decoded = Self::base64_url_decode(cursor)?;
        let Ok(Value::Array(data)) = decode_assoc(&decoded, 8, false) else {
            return Err(invalid_value());
        };
        let Some(Value::Array(payload)) = data.get(&Key::from("payload")) else {
            return Err(invalid_value());
        };
        let direction = string_at(payload, "direction");
        let matches = matches!(payload.get(&Key::from("version")), Some(Value::Int(1)))
            && matches!(direction, Some(b"next" | b"prev"))
            && string_at(payload, "order").is_some_and(|order| {
                hash_equals(order_fingerprint, &String::from_utf8_lossy(order))
            })
            && string_at(payload, "context").is_some_and(|hashed| {
                hash_equals(
                    &sha256(context.as_bytes()),
                    &String::from_utf8_lossy(hashed),
                )
            });
        let values = match payload.get(&Key::from("values")) {
            Some(Value::Array(values)) if matches => values,
            _ => {
                return Err(Error::invalid_argument(
                    "The cursor does not match this pagination order.",
                ));
            }
        };
        let json = json_encode(&Value::Array(payload.clone())).map_err(|_| invalid_value())?;
        let signed = string_at(&data, "signature").is_some_and(|signature| {
            hash_equals(
                &hmac_sha256(json.as_bytes(), self.secret.as_bytes()),
                &String::from_utf8_lossy(signature),
            )
        });
        if !signed {
            return Err(Error::invalid_argument("Invalid cursor signature."));
        }
        Ok(DecodedCursor {
            values: Self::validate_values(&values.values().collect::<Vec<_>>())?,
            forward: direction == Some(b"next"),
        })
    }
}
