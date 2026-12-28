//! Port of `Symfony\UX\Css\Engine\AtRuleSorter` (internal): Panda's
//! `sortAtRules()` (packages/core/src/sort-at-rules.ts), a copy of
//! sort-css-media-queries.
//!
//! Upstream's cache of the 1000 last queries is not kept: it only saves
//! time.
//!
//! Upstream: symfony/ux-css src/Engine/AtRuleSorter.php

use std::cmp::Ordering;

use php_value::numeric::string_to_float;

use crate::preg;

/// Which widths and heights a query limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Limits {
    None,
    Min,
    Max,
    Both,
}

impl Limits {
    const fn has_min(self) -> bool {
        matches!(self, Self::Min | Self::Both)
    }

    const fn has_max(self) -> bool {
        matches!(self, Self::Max | Self::Both)
    }
}

/// `compare()`.
#[must_use]
pub fn compare(a: &str, b: &str) -> Ordering {
    let is_print = |query| preg::is_match("/print/i", query);
    match (is_print(a), is_print(b)) {
        (true, true) => {
            let is_print_only = |query| preg::is_match("/^print$/i", query);
            return is_print_only(b)
                .cmp(&is_print_only(a))
                .then_with(|| a.cmp(b));
        }
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        (false, false) => {}
    }

    let limits_a = limits(a);
    let limits_b = limits(b);
    if limits_a.has_min() && limits_b.has_max() {
        return Ordering::Less;
    }
    if limits_a.has_max() && limits_b.has_min() {
        return Ordering::Greater;
    }

    match (query_length(a, limits_a), query_length(b, limits_b)) {
        (None, None) => a.cmp(b),
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(length_a), Some(length_b)) => {
            let order = length_a.total_cmp(&length_b);
            let order = if limits_a.has_max() {
                order.reverse()
            } else {
                order
            };
            order.then_with(|| a.cmp(b))
        }
    }
}

/// The `min` and `max` attributes of a query.
fn limits(query: &str) -> Limits {
    let min = is_limited(query, "min", "width", "(-device-)?")
        || is_limited(query, "min", "height", "(-device)?");
    let max = is_limited(query, "max", "width", "(-device-)?")
        || is_limited(query, "max", "height", "(-device)?");
    match (min, max) {
        (true, true) => Limits::Both,
        (true, false) => Limits::Min,
        (false, true) => Limits::Max,
        (false, false) => Limits::None,
    }
}

/// `queryLength()`; `None` is upstream's `MAX_VALUE`.
fn query_length(query: &str, limits: Limits) -> Option<f64> {
    if let Some(length) = preg::captures(r"/(-?\d*\.?\d+)(ch|em|ex|px|rem)/", query) {
        let number = string_to_float(length.get(1)?.as_bytes());
        return Some(match length.get(2).copied() {
            Some("ch") => number * 8.898_437_5,
            Some("em" | "rem") => number * 16.0,
            Some("ex") => number * 8.296_875,
            _ => number,
        });
    }
    if !limits.has_min() {
        return None;
    }
    let digit = preg::captures(r"/(\d)/", query)?;
    Some(string_to_float(digit.get(1)?.as_bytes()))
}

/// `isMinWidth()`, `isMaxWidth()`, `isMinHeight()` and `isMaxHeight()`:
/// `side` is `min` or `max`, `dimension` `width` or `height`. In upstream's
/// patterns for two widths, the `min` that comes first is written with
/// `min_device`, `(-device-)?`.
fn is_limited(query: &str, side: &str, dimension: &str, min_device: &str) -> bool {
    let min_first =
        format!(r"/(!?\(\s*min{min_device}-{dimension})(.|\n)+\(\s*max(-device)?-{dimension}/i");
    let max_first =
        format!(r"/(!?\(\s*max(-device)?-{dimension})(.|\n)+\(\s*min(-device)?-{dimension}/i");
    let (both_true, both_false) = if side == "min" {
        (min_first, max_first)
    } else {
        (max_first, min_first)
    };
    if preg::is_match(&both_true, query) {
        return true;
    }
    if preg::is_match(&both_false, query) {
        return false;
    }
    preg::is_match(&format!(r"/\(\s*{side}(-device)?-{dimension}/i"), query)
}
