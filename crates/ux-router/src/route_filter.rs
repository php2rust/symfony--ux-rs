//! Port of `Symfony\UX\Router\RouteFilter`: which routes are exposed to
//! JavaScript, from the `routes` patterns and the `expose` route option.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router src/RouteFilter.php

use php_pcre::{Pcre, preg_quote};
use php_value::Value;
use php_value::string::trim;
use symfony_routing::route::Route;

use crate::error::Error;

/// `RouteFilter::class`.
pub const CLASS: &str = "Symfony\\UX\\Router\\RouteFilter";

/// `final class RouteFilter`.
#[derive(Debug, Clone)]
pub struct RouteFilter {
    include_regex: Option<Pcre>,
    exclude_regex: Option<Pcre>,
}

impl RouteFilter {
    /// `new RouteFilter($patterns)`: a pattern that starts with `!`
    /// excludes, `*` is a wildcard.
    ///
    /// # Errors
    ///
    /// `Error` (PHP's `preg_grep()` warning) when a pattern makes a regex
    /// that cannot compile.
    pub fn new<S: AsRef<[u8]>>(patterns: &[S]) -> Result<Self, Error> {
        let mut included_patterns: Vec<&[u8]> = Vec::new();
        let mut excluded_patterns: Vec<&[u8]> = Vec::new();
        for pattern in patterns {
            let pattern = pattern.as_ref();
            if let Some(excluded) = pattern.strip_prefix(b"!") {
                excluded_patterns.push(excluded);
            } else {
                included_patterns.push(pattern);
            }
        }

        Ok(Self {
            include_regex: Self::build_regex(&included_patterns)?,
            exclude_regex: Self::build_regex(&excluded_patterns)?,
        })
    }

    /// `isExposed($name, $route)`.
    #[must_use]
    pub fn is_exposed(&self, name: &[u8], route: &Route) -> bool {
        if let Some(Value::Bool(expose)) = route.option(b"expose") {
            return *expose;
        }

        let mut names: Vec<&[u8]> = vec![name];
        let canonical_name = route.default_value(b"_canonical_route");
        if let Some(Value::String(canonical_name)) = canonical_name {
            names.push(canonical_name.as_bytes());
        }

        let Some(include_regex) = &self.include_regex else {
            return false;
        };
        if !grep(include_regex, &names) {
            return false;
        }

        self.exclude_regex
            .as_ref()
            .is_none_or(|exclude_regex| !grep(exclude_regex, &names))
    }

    /// `buildRegex($patterns)`.
    fn build_regex(patterns: &[&[u8]]) -> Result<Option<Pcre>, Error> {
        let mut regex_patterns: Vec<(&[u8], Vec<u8>)> = Vec::new();
        for pattern in patterns {
            let pattern = trim(pattern);
            if !pattern.is_empty() {
                let quoted = replace(&preg_quote(pattern, Some(b'/')), b"\\*", b".*");
                // $regexPatterns[$pattern] = ...: a later equal pattern
                // keeps the first one's place
                match regex_patterns.iter_mut().find(|(p, _)| *p == pattern) {
                    Some(entry) => entry.1 = quoted,
                    None => regex_patterns.push((pattern, quoted)),
                }
            }
        }

        if regex_patterns.is_empty() {
            return Ok(None);
        }

        let alternatives: Vec<Vec<u8>> = regex_patterns.into_iter().map(|(_, r)| r).collect();
        let regex = [b"/^(?:".as_slice(), &alternatives.join(&b'|'), b")$/"].concat();
        Pcre::new(&regex)
            .map(Some)
            .map_err(|e| Error::new("Error", e.to_string()))
    }
}

/// `[] !== preg_grep($regex, $names)`. A name the regex cannot match
/// (`preg_grep()` fails) is not kept.
fn grep(regex: &Pcre, names: &[&[u8]]) -> bool {
    names
        .iter()
        .any(|name| regex.is_match(name).unwrap_or(false))
}

/// `str_replace($search, $replace, $subject)`.
fn replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}
