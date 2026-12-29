//! Port of `Symfony\UX\Css\Engine\Units` (internal): Panda's unit
//! conversions (packages/shared/src/unit-conversion.ts).
//!
//! Upstream: symfony/ux-css src/Engine/Units.php

use crate::engine::js_value;
use crate::exception::Error;
use crate::preg;

/// `BASE_FONT_SIZE`.
const BASE_FONT_SIZE: f64 = 16.0;

/// `toPx()`.
pub fn to_px(value: &str) -> Result<String, Error> {
    match unit(value) {
        None | Some("px") => Ok(value.to_owned()),
        Some(_) => Ok(js_value::float_text(parse_float(value) * BASE_FONT_SIZE)? + "px"),
    }
}

/// `toRem()`.
pub fn to_rem(value: &str) -> Result<String, Error> {
    match unit(value) {
        None | Some("rem") => Ok(value.to_owned()),
        Some("em") => Ok(js_value::float_text(parse_float(value))? + "rem"),
        Some(_) => Ok(js_value::float_text(parse_float(value) / BASE_FONT_SIZE)? + "rem"),
    }
}

/// `parseFloat()`: NaN when the value does not start with a number.
#[must_use]
pub fn parse_float(value: &str) -> f64 {
    let is_space = |c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{0B}' | '\u{0C}');
    js_value::leading_number(value.trim_start_matches(is_space)).unwrap_or(f64::NAN)
}

/// `unit()`.
fn unit(value: &str) -> Option<&str> {
    preg::captures(r"/-?\d+(?:\.\d+|\d*)(px|em|rem)/", value)?
        .get(1)
        .copied()
}
