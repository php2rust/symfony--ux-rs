//! Port of `Symfony\UX\Turbo\Helper\TurboStream`: the `<turbo-stream>`
//! elements of the stream actions.
//!
//! The arguments are Rust strings, so always valid UTF-8:
//! `htmlspecialchars()`'s `ENT_SUBSTITUTE` never applies.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Helper/TurboStream.php

use std::fmt::Write as _;

use php_value::html::htmlspecialchars;
use php_value::{Key, PhpArray, Value};

use crate::error::{Error, Result, TYPE_ERROR};

/// `TurboStream::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Helper\\TurboStream";

/// `htmlspecialchars($string)`.
pub(crate) fn escape(string: &str) -> String {
    String::from_utf8_lossy(&htmlspecialchars(string.as_bytes())).into_owned()
}

/// Appends to the element(s) designated by the target CSS selector.
#[must_use]
pub fn append(target: &str, html: &str) -> String {
    wrap("append", target, html, "")
}

/// Prepends to the element(s) designated by the target CSS selector.
#[must_use]
pub fn prepend(target: &str, html: &str) -> String {
    wrap("prepend", target, html, "")
}

/// `' method="morph"'` when `morph`.
const fn morph_attribute(morph: bool) -> &'static str {
    if morph { " method=\"morph\"" } else { "" }
}

/// Replaces the element(s) designated by the target CSS selector.
#[must_use]
pub fn replace(target: &str, html: &str, morph: bool) -> String {
    wrap("replace", target, html, morph_attribute(morph))
}

/// Updates the content of the element(s) designated by the target CSS
/// selector.
#[must_use]
pub fn update(target: &str, html: &str, morph: bool) -> String {
    wrap("update", target, html, morph_attribute(morph))
}

/// Removes the element(s) designated by the target CSS selector.
#[must_use]
pub fn remove(target: &str) -> String {
    format!(
        "<turbo-stream action=\"remove\" targets=\"{}\"></turbo-stream>",
        escape(target)
    )
}

/// Inserts before the element(s) designated by the target CSS selector.
#[must_use]
pub fn before(target: &str, html: &str) -> String {
    wrap("before", target, html, "")
}

/// Inserts after the element(s) designated by the target CSS selector.
#[must_use]
pub fn after(target: &str, html: &str) -> String {
    wrap("after", target, html, "")
}

/// Initiates a Page Refresh to render new content with morphing.
#[must_use]
pub fn refresh(request_id: Option<&str>) -> String {
    request_id.map_or_else(
        || "<turbo-stream action=\"refresh\"></turbo-stream>".to_owned(),
        |request_id| {
            format!(
                "<turbo-stream action=\"refresh\" request-id=\"{}\"></turbo-stream>",
                escape(request_id)
            )
        },
    )
}

/// The string of a key (`htmlspecialchars($key)` converts an int key).
fn key_string(key: &Key) -> String {
    key.to_value()
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// Custom action and attributes.
///
/// Set boolean attributes (e.g., `disabled`) by providing the attribute
/// name as key with `null` as value.
///
/// # Errors
///
/// `\InvalidArgumentException` when `attr` has an `action` or `targets`
/// key, and `\TypeError` for a value that is not a string, an int, a
/// float, a bool or `null`.
pub fn action(action: &str, target: &str, html: &str, attr: &PhpArray) -> Result<String> {
    if attr.contains_key(&Key::from("action")) || attr.contains_key(&Key::from("targets")) {
        return Err(Error::invalid_argument(
            "The \"action\" and \"targets\" attributes are reserved and cannot be used.",
        ));
    }

    let mut attr_string = String::new();
    for (key, value) in attr.iter() {
        let key = key_string(key);
        if !is_attribute_name(&key) {
            return Err(Error::invalid_argument(format!(
                "The attribute name \"{key}\" is not a valid HTML attribute name."
            )));
        }
        match value {
            Value::Null => {
                let _ = write!(attr_string, " {key}");
            }
            Value::Int(_) | Value::Float(_) => {
                let value = value
                    .to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                let _ = write!(attr_string, " {key}=\"{value}\"");
            }
            _ => {
                let Some(value) = value.to_php_string() else {
                    return Err(Error::new(
                        TYPE_ERROR,
                        format!(
                            "htmlspecialchars(): Argument #1 ($string) must be of type string, {} given",
                            value.debug_type()
                        ),
                    ));
                };
                let _ = write!(
                    attr_string,
                    " {key}=\"{}\"",
                    escape(&value.to_string_lossy())
                );
            }
        }
    }

    Ok(wrap(&escape(action), target, html, &attr_string))
}

/// `preg_match('/^[a-zA-Z_:@][a-zA-Z0-9_:.@-]*$/D', $name)`.
fn is_attribute_name(name: &str) -> bool {
    let is_first = |b: u8| b.is_ascii_alphabetic() || matches!(b, b'_' | b':' | b'@');
    let mut bytes = name.bytes();
    bytes.next().is_some_and(is_first)
        && bytes.all(|b| is_first(b) || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
}

/// `wrap($action, $target, $html, $attr)`.
fn wrap(action: &str, target: &str, html: &str, attr: &str) -> String {
    format!(
        "<turbo-stream action=\"{action}\" targets=\"{}\"{attr}>\n    <template>{html}</template>\n</turbo-stream>",
        escape(target)
    )
}
