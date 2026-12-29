//! Port of `SizeParser`: human-readable sizes, such as `5M`.
//!
//! Upstream: symfony/ux-upload src/Util/SizeParser.php

use php_value::ops::to_int;
use php_value::{PhpString, Value};

use crate::exception::{Error, Result};

/// `SizeParser::parse($size)`: the bytes of a size such as `5M`, `100K` or
/// `1G`; an integer is a number of bytes.
///
/// # Errors
///
/// `InvalidArgumentException` for text of another form, and PHP's
/// `TypeError` for a size that an integer cannot hold.
pub fn parse(size: &Value) -> Result<i64> {
    let text = match size {
        Value::Int(size) => return Ok(*size),
        Value::String(text) => text,
        other => &other.to_php_string().unwrap_or_default(),
    };
    parse_text(text)
}

fn parse_text(size: &PhpString) -> Result<i64> {
    let invalid =
        || Error::InvalidArgument(format!("Invalid size \"{}\".", size.to_string_lossy()));
    let bytes = size.as_bytes();
    // `$` also matches before a last newline.
    let bytes = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let (digits, power) = match bytes.split_last() {
        Some((unit, digits)) if unit.is_ascii_alphabetic() => {
            let power = match unit.to_ascii_uppercase() {
                b'K' => 1,
                b'M' => 2,
                b'G' => 3,
                b'T' => 4,
                _ => return Err(invalid()),
            };
            (digits, power)
        }
        _ => (bytes, 0),
    };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(invalid());
    }
    let value = to_int(&Value::string(digits.to_vec()));
    (0..power)
        .try_fold(value, |value, _| value.checked_mul(1024))
        .ok_or_else(|| {
            Error::thrown(
                "TypeError",
                "Symfony\\UX\\Upload\\Util\\SizeParser::parse(): Return value must be of type int, float returned",
            )
        })
}
