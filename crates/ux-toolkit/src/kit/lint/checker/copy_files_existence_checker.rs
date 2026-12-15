//! `CopyFilesExistenceChecker`: a copy-files source that does not exist,
//! or an empty one.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/CopyFilesExistenceChecker.php

use std::fs;

use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::is_dir;
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::recipe::join;

/// `final class CopyFilesExistenceChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CopyFilesExistenceChecker;

impl KitCheckerInterface for CopyFilesExistenceChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            for (source, _) in &recipe.manifest.copy_files {
                let source_path = join(&[&recipe.absolute_path, source])?;
                if fs::metadata(&source_path).is_err() {
                    issues.push(LintIssue::new(
                        LintSeverity::Error,
                        "copy-files.missing",
                        format!("copy-files source \"{source}\" does not exist."),
                        Some(&recipe.name),
                        Some(source),
                    ));
                    continue;
                }

                let is_empty = || {
                    fs::read_dir(&source_path).map_or(true, |mut entries| entries.next().is_none())
                };
                if is_dir(&source_path) && is_empty() {
                    issues.push(LintIssue::new(
                        LintSeverity::Warning,
                        "copy-files.empty",
                        format!("copy-files source directory \"{source}\" is empty."),
                        Some(&recipe.name),
                        Some(source),
                    ));
                }
            }
        }
        Ok(issues)
    }
}
