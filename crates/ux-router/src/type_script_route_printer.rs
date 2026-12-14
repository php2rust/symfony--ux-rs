//! Port of `Symfony\UX\Router\TypeScriptRoutePrinter`: the TypeScript
//! type of a route (`Route<{ ... }, "canonical">`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router src/TypeScriptRoutePrinter.php

use std::str;
use std::sync::LazyLock;

use php_pcre::Pcre;
use php_value::{Key, PhpString, Value};
use symfony_routing::route::Route;

use crate::error::Error;
use crate::json::json_encode;

/// `TypeScriptRoutePrinter::class`.
pub const CLASS: &str = "Symfony\\UX\\Router\\TypeScriptRoutePrinter";

/// `LITERALS_REGEX`: requirements that list literals (`en|fr`, `\d`
/// excluded).
#[expect(clippy::expect_used, reason = "the pattern is a constant, valid regex")]
static LITERALS_REGEX: LazyLock<Pcre> = LazyLock::new(|| {
    Pcre::new(br"/^(?:[A-Za-z0-9_]|\\[-.])+(?:\|(?:[A-Za-z0-9_]|\\[-.])+)*$/")
        .expect("a valid pattern")
});

/// `final class TypeScriptRoutePrinter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeScriptRoutePrinter;

impl TypeScriptRoutePrinter {
    /// `print($route)`.
    ///
    /// # Errors
    ///
    /// What compiling the route throws, and `JsonException`.
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn print(self, route: &Route) -> Result<String, Error> {
        let defaults = route.defaults();
        let mut compiled = route.clone();
        let variables: Vec<Vec<u8>> = compiled
            .compile()?
            .variables()
            .values()
            .filter_map(|v| v.to_php_string().map(|s| s.as_bytes().to_vec()))
            .collect();

        let mut properties: Vec<String> = Vec::new();
        for variable in &variables {
            let optional = b"_locale" == variable.as_slice()
                || defaults.contains_key(&Key::from_bytes(variable));
            properties.push(format!(
                "{}{}: {}",
                json_encode(&Value::string(variable.clone()))?,
                if optional { "?" } else { "" },
                print_variable_type(route.requirement(variable).map(PhpString::as_bytes))?
            ));
        }

        let canonical_name = match defaults.get(&Key::from("_canonical_route")) {
            Some(Value::String(name)) => Some(name),
            _ => None,
        };
        let locale = match defaults.get(&Key::from("_locale")) {
            Some(Value::String(locale)) => Some(locale),
            _ => None,
        };
        if let (Some(_), Some(locale)) = (canonical_name, locale)
            && !variables.iter().any(|v| v.as_slice() == b"_locale")
        {
            properties.push(format!(
                "\"_locale\"?: {}",
                json_encode(&Value::String(locale.clone()))?
            ));
        }

        let parameters = if properties.is_empty() {
            "Record<never, never>".to_owned()
        } else {
            format!("{{ {} }}", properties.join("; "))
        };

        if let Some(canonical_name) = canonical_name {
            return Ok(format!(
                "Route<{parameters}, {}>",
                json_encode(&Value::String(canonical_name.clone()))?
            ));
        }

        Ok(if properties.is_empty() {
            "Route".to_owned()
        } else {
            format!("Route<{parameters}>")
        })
    }
}

/// `printVariableType($requirement)`.
fn print_variable_type(requirement: Option<&[u8]>) -> Result<String, Error> {
    let Some(requirement) = requirement else {
        return Ok("string | number".to_owned());
    };
    if !LITERALS_REGEX.is_match(requirement).unwrap_or(false) {
        return Ok("string | number".to_owned());
    }

    let mut types: Vec<String> = Vec::new();
    for literal in requirement.split(|&c| c == b'|') {
        let literal = stripslashes(literal);
        let encoded = json_encode(&Value::string(literal.clone()))?;
        if !types.contains(&encoded) {
            types.push(encoded);
        }
        if ctype_digit(&literal) && is_canonical_int(&literal) {
            let number = String::from_utf8_lossy(&literal).into_owned();
            if !types.contains(&number) {
                types.push(number);
            }
        }
    }

    Ok(types.join(" | "))
}

/// `stripslashes($string)`.
fn stripslashes(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\' {
            match s.get(i + 1) {
                Some(b'0') => out.push(0),
                Some(&c) => out.push(c),
                None => {}
            }
            i += 2;
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

/// `ctype_digit($text)` for a string.
fn ctype_digit(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(u8::is_ascii_digit)
}

/// `(string) (int) $literal === $literal` for a string of digits: no
/// leading zero (except `0` itself) and within `PHP_INT_MAX`.
fn is_canonical_int(s: &[u8]) -> bool {
    str::from_utf8(s)
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .is_some_and(|n| n.to_string().as_bytes() == s)
}
