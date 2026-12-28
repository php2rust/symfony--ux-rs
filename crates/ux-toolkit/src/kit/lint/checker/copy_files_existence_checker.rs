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

/// `final class CopyFilesExistenceChecker`: every `copy-files` source path,
/// of the kit and of its recipes, exists on disk and is not empty.
#[derive(Debug, Clone, Copy, Default)]
pub struct CopyFilesExistenceChecker;

impl KitCheckerInterface for CopyFilesExistenceChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = check_copy_files(None, &kit.absolute_path, &kit.manifest.copy_files)?;
        for recipe in kit.get_recipes(None) {
            issues.extend(check_copy_files(
                Some(&recipe.name),
                &recipe.absolute_path,
                &recipe.manifest.copy_files,
            )?);
        }
        Ok(issues)
    }
}

/// `checkCopyFiles($owner)`: `recipe` is the name of a recipe, `None` for
/// the kit.
fn check_copy_files(
    recipe: Option<&str>,
    absolute_path: &str,
    copy_files: &[(String, String)],
) -> Result<Vec<LintIssue>> {
    let mut issues = Vec::new();
    for (source, _) in copy_files {
        let source_path = join(&[absolute_path, source])?;
        if fs::metadata(&source_path).is_err() {
            issues.push(LintIssue::new(
                LintSeverity::Error,
                "copy-files.missing",
                format!("copy-files source \"{source}\" does not exist."),
                recipe,
                Some(source),
            ));
            continue;
        }

        let is_empty =
            || fs::read_dir(&source_path).map_or(true, |mut entries| entries.next().is_none());
        if is_dir(&source_path) && is_empty() {
            issues.push(LintIssue::new(
                LintSeverity::Warning,
                "copy-files.empty",
                format!("copy-files source directory \"{source}\" is empty."),
                recipe,
                Some(source),
            ));
        }
    }
    Ok(issues)
}
