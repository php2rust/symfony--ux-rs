//! Port of `Symfony\UX\Map\Test\RendererTestCase`.
//!
//! It renders a map, checks that its elements have a computed `@id`, and compares the prettified
//! HTML with the snapshot file that spatie/phpunit-snapshot-assertions
//! wrote for the PHP test.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Test/RendererTestCase.php

#![expect(
    clippy::panic,
    reason = "test helpers: a failed check is a test failure"
)]

use std::fs;
use std::path::Path;

use php_value::PhpArray;

use crate::map::Map;
use crate::renderer::renderer_interface::RendererInterface;

/// The `Elements` properties of `Map`.
const ELEMENTS_PROPERTIES: [&str; 5] =
    ["markers", "polygons", "polylines", "circles", "rectangles"];

/// `testRenderMap($renderer, $map, $attributes)` against the snapshot
/// file at `snapshot`.
///
/// # Panics
///
/// When rendering fails, an element has no computed `@id`, the snapshot
/// cannot be read, or the HTML differs from it.
pub fn test_render_map(
    renderer: &dyn RendererInterface,
    map: &mut Map,
    attributes: &PhpArray,
    snapshot: &Path,
) {
    let html = renderer
        .render_map(map, attributes)
        .unwrap_or_else(|e| panic!("{e}"));
    let pretty = prettify(&html);

    assert_elements_have_computed_id(&pretty);

    let expected = fs::read_to_string(snapshot)
        .unwrap_or_else(|e| panic!("{}: {e}", snapshot.display()))
        .replace("\r\n", "\n");
    assert_eq!(expected, pretty, "{}", snapshot.display());
}

/// `prettify($html)`.
#[must_use]
pub fn prettify(html: &str) -> String {
    // preg_replace('/ ([a-zA-Z-]+=")/', "\n  $1", $html)
    let bytes = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b' ' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && (bytes[end].is_ascii_alphabetic() || bytes[end] == b'-') {
                end += 1;
            }
            if end > start && bytes.get(end) == Some(&b'=') && bytes.get(end + 1) == Some(&b'"') {
                out.push_str(&html[last..i]);
                out.push_str("\n  ");
                out.push_str(&html[start..end + 2]);
                last = end + 2;
                i = end + 2;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&html[last..]);

    let html = out.replace("\">", "\"\n>");

    format!(
        "<!-- This HTML has been prettified for testing purposes, and may not represent the actual HTML output.\n     Run \"php vendor/bin/phpunit -d --update-snapshots\" to update the snapshot. -->\n{html}"
    )
}

/// `assertElementsHaveComputedId($html)`.
///
/// # Panics
///
/// When a property is missing from the HTML or its elements have no
/// computed `@id`.
pub fn assert_elements_have_computed_id(html: &str) {
    for property in ELEMENTS_PROPERTIES {
        let Some(value) = controller_value(html, property) else {
            panic!(
                "It looks like the property \"{property}\" is missing from \"Map::toArray()\" normalization."
            );
        };

        if value == "[]" {
            continue;
        }

        assert!(
            value.contains("@id") && !value.contains("&quot;@id&quot;:null"),
            "It looks like the \"AbstractRendered::getMapAttributes()\" has not been updated to compute \"@id\" attribute of \"{property}\" property."
        );
    }
}

/// The first match of
/// `/data-symfony--ux-[a-z-]+-map-<property>-value="([^"]+)"/`.
fn controller_value<'a>(html: &'a str, property: &str) -> Option<&'a str> {
    const PREFIX: &str = "data-symfony--ux-";
    let suffix = format!("-map-{property}-value=\"");
    let mut search = 0;
    while let Some(found) = html[search..].find(PREFIX) {
        let start = search + found + PREFIX.len();
        let rest = &html[start..];
        let name_len = rest
            .bytes()
            .take_while(|b| b.is_ascii_lowercase() || *b == b'-')
            .count();
        // [a-z-]+ is greedy: the longest name followed by the suffix.
        let value = (1..=name_len)
            .rev()
            .find(|&cut| rest[cut..].starts_with(&suffix))
            .map(|cut| &rest[cut + suffix.len()..])
            .map(|tail| &tail[..tail.find('"').unwrap_or(0)])
            .filter(|value| !value.is_empty());
        if value.is_some() {
            return value;
        }
        search = start;
    }
    None
}
