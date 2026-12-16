//! `DocChecker`: a recipe without README.md.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/DocChecker.php

use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};

/// `final class DocChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DocChecker;

impl KitCheckerInterface for DocChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        Ok(kit
            .get_recipes(None)
            .into_iter()
            .filter(|recipe| recipe.doc.is_none())
            .map(|recipe| {
                LintIssue::new(
                    LintSeverity::Warning,
                    "doc.missing",
                    "Recipe has no \"README.md\"; its documentation is generated from the manifest and examples only.",
                    Some(&recipe.name),
                    None,
                )
            })
            .collect())
    }
}
