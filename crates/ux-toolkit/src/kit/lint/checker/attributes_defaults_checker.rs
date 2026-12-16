//! `AttributesDefaultsChecker`: enforces where component attributes are
//! rendered relative to `attributes.defaults()`.
//!
//! `attributes.defaults()` is for values the consumer may override or extend — in practice
//! `data-controller`/`data-action`, `aria-label` plus a few overridable HTML defaults (`type`, `alt`).
//! Identity and state attributes must instead be rendered directly as literal attributes, so they are
//! always present and can neither be silently dropped nor overridden:
//!
//!  - `data-slot` is a structural marker (Shadcn) consumers must never override (checked in every kit);
//!  - every other `data-*`/`aria-*` attribute must be a literal attribute so it is always present;
//!    only `data-controller`/`data-action` and `aria-label` may stay in `defaults()` (checked only in
//!    Tailwind kits, detected by the `tailwind_merge`/`tailwind_classes` idiom).
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/AttributesDefaultsChecker.php

use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::{find_files, is_dir};
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::recipe::join;
use crate::regex;

const DEFAULTS_CALL: &str = ".defaults(";

const RE_DATA_SLOT_KEY: &str = r#"/(['"])data-slot\1\s*:/"#;

/// Captures every `data-*`/`aria-*` key of a `defaults()` dict literal; forbidden ones are those
/// not in [`ALLOWED_IN_DEFAULTS`].
const RE_TAILWIND_KEY: &str = r#"/(['"])(?<key>(?:data|aria)-[a-z0-9-]+)\1\s*:/"#;

/// Keys allowed inside `defaults()` for Tailwind kits. `data-slot` is allowed here because it is
/// already reported by Rule A, so it is not flagged twice.
const ALLOWED_IN_DEFAULTS: &[&str] = &["data-controller", "data-action", "data-slot", "aria-label"];

/// `final class AttributesDefaultsChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AttributesDefaultsChecker;

impl KitCheckerInterface for AttributesDefaultsChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            let templates_dir = join(&[&recipe.absolute_path, "templates"])?;
            if !is_dir(&templates_dir) {
                continue;
            }

            for file in find_files(&templates_dir, &["*.html.twig"], true)? {
                check_file(
                    &mut issues,
                    &recipe.name,
                    &file.relative_pathname,
                    &file.contents,
                );
            }
        }
        Ok(issues)
    }
}

fn check_file(issues: &mut Vec<LintIssue>, recipe: &str, file: &str, contents: &str) {
    let is_tailwind = contents.contains("tailwind_merge") || contents.contains("tailwind_classes");

    let mut offset = 0;
    while let Some(found) = contents
        .get(offset..)
        .and_then(|rest| rest.find(DEFAULTS_CALL))
    {
        let start = offset + found;
        offset = start + DEFAULTS_CALL.len();
        let open_paren = start + DEFAULTS_CALL.len() - 1;

        let Some(args) = extract_balanced(contents.as_bytes(), open_paren) else {
            break;
        };
        let args = String::from_utf8_lossy(args);

        let line = contents
            .get(..start)
            .unwrap_or_default()
            .matches('\n')
            .count()
            + 1;

        // Rule A (all kits): `data-slot` must never live inside `defaults()`.
        if regex::is_match(RE_DATA_SLOT_KEY, &args) {
            issues.push(LintIssue::new(
                LintSeverity::Error,
                "component.attributes.data-slot-in-defaults",
                format!(
                    "`data-slot` must not be defined inside `attributes.defaults()` (line {line}): render it directly as a literal attribute (e.g. `data-slot=\"...\"`). It is a structural marker consumers must not override."
                ),
                Some(recipe),
                Some(file),
            ));
        }

        // Rule B (Tailwind kits only): identity/state attributes must be rendered directly.
        if is_tailwind {
            for key in find_forbidden_keys(&args) {
                issues.push(LintIssue::new(
                    LintSeverity::Error,
                    "component.attributes.state-in-defaults",
                    format!(
                        "`{key}` must not be defined inside `attributes.defaults()` (line {line}): only `data-controller`, `data-action` and `aria-label` may live in `defaults()`. Render the other ARIA, Stimulus value (`data-*-value`) and state `data-*` attributes directly so they are always present."
                    ),
                    Some(recipe),
                    Some(file),
                ));
            }
        }
    }
}

fn find_forbidden_keys(args: &str) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for captures in regex::all(RE_TAILWIND_KEY, args) {
        let key = captures.name("key");
        if ALLOWED_IN_DEFAULTS.contains(&key) || keys.iter().any(|k| k == key) {
            continue;
        }
        keys.push(key.to_owned());
    }
    keys
}

/// Returns the bytes between the parentheses opened at `open_paren`, honoring quoted strings so
/// parentheses inside string literals do not unbalance the scan. Returns `None` when unbalanced.
fn extract_balanced(s: &[u8], open_paren: usize) -> Option<&[u8]> {
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut quote = 0_u8;

    for i in open_paren..s.len() {
        let ch = s[i];

        if in_string {
            // PHP's `$s[$i - 1]` for $i = 0 reads the last byte; a quote at 0 never closes a string.
            if ch == quote && i > 0 && s[i - 1] != b'\\' {
                in_string = false;
            }
            continue;
        }

        match ch {
            b'\'' | b'"' => {
                in_string = true;
                quote = ch;
            }
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return s.get(open_paren + 1..i);
                }
            }
            _ => {}
        }
    }

    None
}
