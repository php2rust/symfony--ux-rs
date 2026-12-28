//! Port of `Symfony\UX\Css\Engine\Selectors` (internal): Panda's
//! `parseSelectors()` and `getResolvedSelectors()`
//! (packages/core/src/stringify.ts).
//!
//! Upstream: symfony/ux-css src/Engine/Selectors.php

use crate::engine::condition_parser::rtrim;
use crate::engine::js_value;
use crate::preg;

/// `parse()`.
#[must_use]
pub fn parse(selector: &str) -> Vec<String> {
    split(selector)
        .into_iter()
        .map(|part| js_value::trim(part).to_owned())
        .collect()
}

/// `extractTrailingPseudos()`: Panda's function of the same name.
///
/// It is in packages/core/src/selector.ts, and gives the pseudo-elements that every selector
/// of the list ends with, and the list without them; `None` and the list as
/// it was when there are none.
#[must_use]
pub fn extract_trailing_pseudos(selector: &str) -> (Option<String>, String) {
    let selectors = split(selector);
    // the pseudo-elements at the end of each selector, last first
    let pseudos: Vec<Vec<&str>> = selectors
        .iter()
        .map(|part| {
            let mut rest = rtrim(part);
            let mut pseudos = Vec::new();
            while let Some(pseudo) = trailing_pseudo(rest) {
                pseudos.push(pseudo);
                rest = &rest[..rest.len() - pseudo.len()];
            }
            pseudos
        })
        .collect();

    let mut shared: Vec<&str> = Vec::new();
    if let Some((first, others)) = pseudos.split_first() {
        for (depth, pseudo) in first.iter().enumerate() {
            if others.iter().any(|other| other.get(depth) != Some(pseudo)) {
                break;
            }
            shared.push(pseudo);
        }
    }
    let trailing: String = shared.iter().rev().copied().collect();
    if trailing.is_empty() {
        return (None, selector.to_owned());
    }

    let rebuilt: Vec<String> = selectors
        .iter()
        .map(|part| {
            let rest = rtrim(part);
            let spaces = &part[rest.len()..];
            format!("{}{spaces}", &rest[..rest.len() - trailing.len()])
        })
        .collect();
    (Some(trailing), rebuilt.join(","))
}

/// `resolve()`.
#[must_use]
pub fn resolve(parents: &[String], nested: &[String]) -> Vec<String> {
    let mut resolved = Vec::with_capacity(parents.len() * nested.len());
    for parent in parents {
        for selector in nested {
            if !selector.contains('&') {
                resolved.push(format!("{parent} {selector}"));
            } else if parent.contains([' ', '+', '>', '|', '~'])
                && preg::is_match("/&.*&/", selector)
            {
                resolved.push(selector.replace('&', &format!(":is({parent})")));
            } else {
                resolved.push(selector.replace('&', parent));
            }
        }
    }
    resolved
}

/// `split()`: on the commas outside parentheses.
fn split(selector: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_i64;
    let mut start = 0;
    let mut escaped = false;
    for (index, c) in selector.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&selector[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    if start < selector.len() {
        parts.push(&selector[start..]);
    }
    parts
}

/// `trailingPseudo()`: the pseudo-element at the end of a selector, with
/// its argument.
fn trailing_pseudo(selector: &str) -> Option<&str> {
    let end = if selector.ends_with(')') {
        let mut depth = 0_i64;
        selector.bytes().enumerate().rev().find_map(|(index, b)| {
            match b {
                b')' => depth += 1,
                b'(' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(index)
        })?
    } else {
        selector.len()
    };
    // `/::[-\w]+$/`
    let name_start = selector[..end]
        .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .len();
    if name_start == end {
        return None;
    }
    let start = selector[..name_start].strip_suffix("::")?.len();
    Some(&selector[start..])
}
