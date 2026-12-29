//! Port of `Symfony\UX\Css\Engine\JsValue` (internal): JavaScript's string
//! conversions, so that values come out exactly as in Panda.
//!
//! The engine works on UTF-8 text: [`text()`] gives upstream's exception
//! for a PHP string that is not valid UTF-8.
//!
//! Upstream: symfony/ux-css src/Engine/JsValue.php

use std::borrow::Cow;

use php_value::numeric::{float_to_string, hexdec, json_float, octdec, string_to_float};
use php_value::{Key, Number, Value};

use crate::exception::Error;

/// `WHITESPACE`: JavaScript's `\s`, as a PCRE class; PCRE's `\s` differs on
/// U+0085 and U+FEFF.
pub const WHITESPACE: &str = r"[\t\n\x{0B}\f\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";

/// Whether `c` is in [`WHITESPACE`].
#[must_use]
pub const fn is_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// The exception for a string that is not valid UTF-8.
fn invalid_utf8() -> Error {
    Error::InvalidArgument("Style values must be valid UTF-8.".to_owned())
}

/// The text of a PHP string.
pub fn text(bytes: &[u8]) -> Result<&str, Error> {
    str::from_utf8(bytes).map_err(|_| invalid_utf8())
}

/// `(string) $key`.
pub fn key_text(key: &Key) -> Result<Cow<'_, str>, Error> {
    match key {
        Key::Int(i) => Ok(Cow::Owned(i.to_string())),
        Key::Str(s) => text(s.as_bytes()).map(Cow::Borrowed),
    }
}

/// `toString()` of a scalar.
pub fn to_string(value: &Value) -> Result<String, Error> {
    match value {
        Value::Bool(b) => Ok(if *b { "true" } else { "false" }.to_owned()),
        Value::Int(i) => Ok(i.to_string()),
        Value::String(s) => text(s.as_bytes()).map(str::to_owned),
        Value::Float(f) => float_text(*f),
        other => Err(Error::type_error(format!(
            "Symfony\\UX\\Css\\Engine\\JsValue::toString(): Argument #1 ($value) must be of type string|int|float|bool, {} given",
            other.debug_type()
        ))),
    }
}

/// `toString()` of a float.
pub fn float_text(value: f64) -> Result<String, Error> {
    let Some(number) = json_float(value) else {
        return Err(Error::UnsupportedStyle(format!(
            "The number \"{}\" cannot be used as a style value.",
            float_to_string(value)
        )));
    };
    if number.contains('e') {
        return Err(Error::UnsupportedStyle(format!(
            "The number \"{number}\" is written with an exponent, which is not supported."
        )));
    }
    Ok(if number == "-0" {
        "0".to_owned()
    } else {
        number
    })
}

/// `parse()`: Panda's `parseValue()` (packages/core/src/style-decoder.ts):
/// numeric strings become numbers, "true" and "false" booleans.
#[must_use]
pub fn parse(value: &str) -> Value {
    // `$` also matches before a last line feed
    let line = value.strip_suffix('\n').unwrap_or(value);
    if line.len() > 1 && line.starts_with('0') && line.bytes().all(|b| b.is_ascii_digit()) {
        return Value::from(value);
    }
    match (to_number(value), value) {
        (Some(number), _) => number,
        (None, "true") => Value::Bool(true),
        (None, "false") => Value::Bool(false),
        _ => Value::from(value),
    }
}

/// `objectKeys()`: the keys of an object in the order JavaScript enumerates
/// them: integer-like keys first, ascending, then the others as inserted.
#[must_use]
pub fn object_keys(keys: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut indexes: Vec<(u32, String)> = Vec::new();
    let mut others = Vec::new();
    for key in keys {
        // PHP's `$` also matches before a last line feed
        let digits = key.strip_suffix('\n').unwrap_or(&key);
        let index = (!digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && (digits == "0" || !digits.starts_with('0')))
        .then(|| digits.parse::<u32>().ok())
        .flatten()
        .filter(|index| *index < u32::MAX);
        match index {
            Some(index) => indexes.push((index, key)),
            None => others.push(key),
        }
    }
    indexes.sort_by_key(|(index, _)| *index);
    indexes
        .into_iter()
        .map(|(_, key)| key)
        .chain(others)
        .collect()
}

/// `isTruthy()`.
#[must_use]
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0 && !f.is_nan(),
        _ => true,
    }
}

/// `collapseWhitespace()`.
#[must_use]
pub fn collapse_whitespace(value: &str) -> String {
    let mut collapsed = String::with_capacity(value.len());
    let mut in_whitespace = false;
    for c in value.chars() {
        let whitespace = is_whitespace(c);
        if !whitespace {
            collapsed.push(c);
        } else if !in_whitespace {
            collapsed.push(' ');
        }
        in_whitespace = whitespace;
    }
    collapsed
}

/// `trim()`.
#[must_use]
pub fn trim(value: &str) -> &str {
    value.trim_matches(is_whitespace)
}

/// The value without its first `!` or `!important`, and the whitespace
/// before it (the `IMPORTANT` pattern of `ClassNameGenerator` and
/// `StyleDecoder`).
#[must_use]
pub fn remove_important(value: &str) -> String {
    let Some((before, after)) = value.split_once('!') else {
        return value.to_owned();
    };
    let after = match after.split_at_checked("important".len()) {
        Some((word, rest)) if word.eq_ignore_ascii_case("important") => rest,
        _ => after,
    };
    format!("{}{after}", before.trim_end_matches(is_whitespace))
}

/// The length of the decimal number at the start of `text`:
/// `[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?`.
fn number_length(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        bytes
            .iter()
            .skip(from)
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let is_sign = |at: usize| matches!(bytes.get(at), Some(b'+' | b'-'));
    let mut end = usize::from(is_sign(0));
    let whole = digits(end);
    end += whole;
    if bytes.get(end) == Some(&b'.') {
        let decimals = digits(end + 1);
        if whole == 0 && decimals == 0 {
            return None;
        }
        end += 1 + decimals;
    } else if whole == 0 {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let start = end + 1 + usize::from(is_sign(end + 1));
        let exponent = digits(start);
        if exponent > 0 {
            end = start + exponent;
        }
    }
    Some(end)
}

/// The number that `text` starts with, `None` when there is none.
pub(crate) fn leading_number(text: &str) -> Option<f64> {
    let length = number_length(text)?;
    Some(string_to_float(&text.as_bytes()[..length]))
}

/// The digits after a two-character base prefix (`0x`, `0o`, `0b`).
fn based(value: &str, prefix: u8, is_digit: impl Fn(u8) -> bool) -> Option<&[u8]> {
    match value.as_bytes() {
        [b'0', base, digits @ ..]
            if base.eq_ignore_ascii_case(&prefix)
                && !digits.is_empty()
                && digits.iter().all(|b| is_digit(*b)) =>
        {
            Some(digits)
        }
        _ => None,
    }
}

/// `bindec()`.
#[expect(
    clippy::cast_precision_loss,
    reason = "bindec() goes on in float where the int ends"
)]
fn bindec(digits: &[u8]) -> Number {
    digits.iter().fold(Number::Int(0), |number, digit| {
        let bit = i64::from(digit - b'0');
        match number {
            Number::Int(i) => i
                .checked_mul(2)
                .and_then(|i| i.checked_add(bit))
                .map_or_else(
                    || Number::Float((i as f64).mul_add(2.0, bit as f64)),
                    Number::Int,
                ),
            Number::Float(f) => Number::Float(f.mul_add(2.0, bit as f64)),
        }
    })
}

/// `toNumber()`: JavaScript's `Number()` on a string, or `None` for NaN;
/// infinities stay strings.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "an integral float under 2^53 is this int, as upstream compares it"
)]
pub fn to_number(value: &str) -> Option<Value> {
    let value = trim(value);
    if value.is_empty() {
        return Some(Value::Int(0));
    }
    let number = based(value, b'x', |b| b.is_ascii_hexdigit())
        .map(hexdec)
        .or_else(|| based(value, b'o', |b| matches!(b, b'0'..=b'7')).map(octdec))
        .or_else(|| based(value, b'b', |b| matches!(b, b'0' | b'1')).map(bindec));
    match number {
        Some(Number::Int(i)) => return Some(Value::Int(i)),
        Some(Number::Float(f)) => return Some(Value::Float(f)),
        None => {}
    }
    if number_length(value) != Some(value.len()) {
        return None;
    }
    let number = string_to_float(value.as_bytes());
    if !number.is_finite() {
        return None;
    }
    if number.floor() == number
        && number.abs() < 9_007_199_254_740_992.0
        && !(number == 0.0 && value.starts_with('-'))
    {
        return Some(Value::Int(number as i64));
    }
    Some(Value::Float(number))
}
