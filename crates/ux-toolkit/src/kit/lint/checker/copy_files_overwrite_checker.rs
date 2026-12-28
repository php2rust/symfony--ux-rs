//! `CopyFilesOverwriteChecker`: a file that a recipe installs over the
//! file of the kit or of another recipe.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/CopyFilesOverwriteChecker.php

use std::collections::{HashMap, HashSet};

use crate::exception::{ErrorClass, Result};
use crate::file::File;
use crate::kit::Kit;
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::RecipeType;

/// `final class CopyFilesOverwriteChecker`: reports the files that a recipe
/// installs over the kit-global files or over the files of a component
/// recipe.
///
/// Blocks may share files with each other, as an application installs one
/// of them.
#[derive(Debug, Clone, Copy, Default)]
pub struct CopyFilesOverwriteChecker;

impl KitCheckerInterface for CopyFilesOverwriteChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut components: HashMap<&str, &str> = HashMap::new();
        for recipe in kit.get_recipes(Some(RecipeType::Component)) {
            for file in existing(recipe.get_files())? {
                components
                    .entry(&file.destination_relative_path_name)
                    .or_insert(&recipe.name);
            }
        }

        let kit_files: HashSet<&str> = existing(kit.get_files())?
            .iter()
            .map(|file| file.destination_relative_path_name.as_str())
            .collect();

        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            for file in existing(recipe.get_files())? {
                let destination = file.destination_relative_path_name.as_str();
                let component = components.get(destination).copied();

                let message = if kit_files.contains(destination) {
                    format!(
                        "\"{destination}\" is also installed by the kit: installing the recipe overwrites it."
                    )
                } else if let Some(component) = component.filter(|name| *name != recipe.name) {
                    format!(
                        "\"{destination}\" is also installed by the \"{component}\" recipe: installing both overwrites one of them."
                    )
                } else {
                    continue;
                };

                issues.push(LintIssue::new(
                    LintSeverity::Error,
                    "copy-files.overwrite",
                    message,
                    Some(&recipe.name),
                    Some(&file.source_relative_path_name),
                ));
            }
        }
        Ok(issues)
    }
}

/// `getFiles($source)`: no file for a missing directory, which
/// `CopyFilesExistenceChecker` reports.
fn existing(files: Result<&[File]>) -> Result<&[File]> {
    match files {
        Err(e) if e.class() == ErrorClass::DirectoryNotFound => Ok(&[]),
        files => files,
    }
}
