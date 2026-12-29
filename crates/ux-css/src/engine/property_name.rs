//! Port of `Symfony\UX\Css\Engine\PropertyName` (internal): Panda's
//! `hypenateProperty()` (packages/shared/src/hypenate-property.ts).
//!
//! Upstream: symfony/ux-css src/Engine/PropertyName.php

/// `toCss()`.
#[must_use]
pub fn to_css(property: &str) -> String {
    if property.starts_with("--") {
        return property.to_owned();
    }
    let hyphenated = hyphenate(property);
    if hyphenated.starts_with("ms-") {
        format!("-{hyphenated}")
    } else {
        hyphenated
    }
}

/// `strtolower(preg_replace('/[A-Z]/', '-$0', $name))`.
#[must_use]
pub fn hyphenate(name: &str) -> String {
    let mut hyphenated = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            hyphenated.push('-');
        }
        hyphenated.push(c.to_ascii_lowercase());
    }
    hyphenated
}
