//! `MissingRecipeManifestChecker`: a directory of the kit without a
//! `manifest.json`.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/MissingRecipeManifestChecker.php

use std::{fs, io};

use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::is_dir;
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::recipe::join;

/// `final class MissingRecipeManifestChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MissingRecipeManifestChecker;

impl KitCheckerInterface for MissingRecipeManifestChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        // scandir(): sorted names; `false` (an unreadable directory) yields nothing.
        let Ok(read_dir) = fs::read_dir(&kit.absolute_path) else {
            return Ok(Vec::new());
        };
        let mut entries: Vec<String> = read_dir
            .filter_map(io::Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        entries.sort();

        let mut issues = Vec::new();
        for entry in entries {
            let dir = join(&[&kit.absolute_path, &entry])?;
            if !is_dir(&dir) {
                continue;
            }
            if fs::metadata(join(&[&dir, "manifest.json"])?).is_err() {
                issues.push(LintIssue::new(
                    LintSeverity::Error,
                    "manifest.missing",
                    format!(
                        "Directory \"{entry}/\" looks like a recipe but contains no \"manifest.json\"."
                    ),
                    Some(&entry),
                    None,
                ));
            }
        }
        Ok(issues)
    }
}
