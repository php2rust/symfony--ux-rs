//! Port of `Symfony\UX\Css\Engine\CssEscaper` (internal): Panda's `esc()`
//! (packages/shared/src/esc.ts).
//!
//! The name is text here, so upstream's exception for a class name that is
//! not valid UTF-8 comes from [`crate::engine::js_value::text`].
//!
//! Upstream: symfony/ux-css src/Engine/CssEscaper.php

use std::fmt::Write;

/// `escape()`.
#[must_use]
pub fn escape(class_name: &str) -> String {
    let mut escaped = String::with_capacity(class_name.len() + 8);
    let mut rest = class_name;

    // `^-?[0-9]`, else `^-`
    let unsigned = rest.strip_prefix('-').unwrap_or(rest);
    if let Some(digit) = unsigned.chars().next().filter(char::is_ascii_digit) {
        if unsigned.len() < rest.len() {
            escaped.push('-');
        }
        push_code(&mut escaped, digit);
        rest = &unsigned[1..];
    } else if unsigned.len() < rest.len() {
        escaped.push_str("\\-");
        rest = unsigned;
    }

    for c in rest.chars() {
        match c {
            '\0' => escaped.push('\u{FFFD}'),
            '\u{01}'..='\u{1F}' | '\u{7F}' => push_code(&mut escaped, c),
            '\u{80}'.. | 'A'..='Z' | 'a'..='z' | '0'..='9' | '_' | '-' => escaped.push(c),
            _ => {
                escaped.push('\\');
                escaped.push(c);
            }
        }
    }
    escaped
}

/// `\` and the code of an ASCII character in hexadecimal.
fn push_code(escaped: &mut String, c: char) {
    // writing to a String does not fail
    let _ = write!(escaped, "\\{:x}", u32::from(c));
}
