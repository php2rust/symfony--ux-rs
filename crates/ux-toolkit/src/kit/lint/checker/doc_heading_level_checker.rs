//! `DocHeadingLevelChecker`: a README.md must open with its title, the
//! only level-1 heading.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/DocHeadingLevelChecker.php

use crate::component::component_doc_scanner::php_trim;
use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::regex;

/// `final class DocHeadingLevelChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DocHeadingLevelChecker;

impl KitCheckerInterface for DocHeadingLevelChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            let Some(doc) = recipe.doc.as_deref() else {
                continue;
            };
            let headings = headings(doc);
            let Some((first_level, first_text)) = headings.first() else {
                continue;
            };

            if *first_level != 1 {
                issues.push(LintIssue::new(
                    LintSeverity::Error,
                    "doc.heading_level",
                    format!(
                        "The \"README.md\" must open with its title as a level-1 heading (\"# \"), but starts with \"{first_text}\"."
                    ),
                    Some(&recipe.name),
                    None,
                ));
            }

            for (level, text) in &headings[1..] {
                if *level == 1 {
                    issues.push(LintIssue::new(
                        LintSeverity::Error,
                        "doc.heading_level",
                        format!(
                            "The \"README.md\" heading \"{text}\" must start at level 2 (\"## \"); only the title may be a level-1 heading."
                        ),
                        Some(&recipe.name),
                        None,
                    ));
                }
            }
        }
        Ok(issues)
    }
}

/// The headings found outside fenced code blocks, in order: level and
/// trimmed line.
fn headings(doc: &str) -> Vec<(usize, String)> {
    let mut headings = Vec::new();
    let mut inside_fence = false;
    for line in doc.split('\n') {
        if regex::is_match("/^\\s*```/", line) {
            inside_fence = !inside_fence;
            continue;
        }
        if inside_fence {
            continue;
        }
        if let Some(matches) = regex::first("/^(?<hashes>#{1,6})(?:\\s|$)/", line) {
            headings.push((matches.name("hashes").len(), php_trim(line).to_owned()));
        }
    }
    headings
}
