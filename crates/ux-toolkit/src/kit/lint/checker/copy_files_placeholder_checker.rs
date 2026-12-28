//! `CopyFilesPlaceholderChecker`: a copy-files destination that ignores the
//! directories the application configures.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/CopyFilesPlaceholderChecker.php

use std::fs;

use symfony_filesystem::Path;

use crate::exception::{Error, Result};
use crate::installer::InstallationDirectories;
use crate::kit::Kit;
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::recipe::join;

/// `DEFAULT_DIRECTORIES`.
const DEFAULT_DIRECTORIES: [(&str, &str); 2] = [
    (
        InstallationDirectories::COMPONENTS_DIR_PLACEHOLDER,
        InstallationDirectories::DEFAULT_COMPONENTS_DIR,
    ),
    (
        InstallationDirectories::CONTROLLERS_DIR_PLACEHOLDER,
        InstallationDirectories::DEFAULT_CONTROLLERS_DIR,
    ),
];

/// `final class CopyFilesPlaceholderChecker`: suggests a placeholder for
/// every `copy-files` destination that installs files into a default
/// directory.
#[derive(Debug, Clone, Copy, Default)]
pub struct CopyFilesPlaceholderChecker;

impl KitCheckerInterface for CopyFilesPlaceholderChecker {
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
    for (source, destination) in copy_files {
        for (placeholder, directory) in DEFAULT_DIRECTORIES {
            if !installs_into(absolute_path, source, destination, directory)? {
                continue;
            }

            issues.push(LintIssue::new(
                LintSeverity::Warning,
                "copy-files.placeholder",
                format!(
                    "copy-files destination \"{destination}\" installs files into the default directory \"{directory}\", so it ignores the application configuration: use the \"{placeholder}\" placeholder instead."
                ),
                recipe,
                Some(source),
            ));
        }
    }
    Ok(issues)
}

fn installs_into(
    base_path: &str,
    source: &str,
    destination: &str,
    directory: &str,
) -> Result<bool> {
    if is_base_path(directory, destination)? {
        return Ok(true);
    }

    // A parent directory installs into the default one when the source has the matching subdirectory.
    if !is_base_path(destination, directory)? {
        return Ok(false);
    }
    let subdirectory = Path::make_relative(directory.as_bytes(), destination.as_bytes())
        .map_err(|e| Error::filesystem(&e))?;
    let path = join(&[base_path, source, &String::from_utf8_lossy(&subdirectory)])?;
    Ok(fs::metadata(path).is_ok())
}

/// `Path::isBasePath($basePath, $ofPath)`.
fn is_base_path(base_path: &str, of_path: &str) -> Result<bool> {
    Path::is_base_path(base_path.as_bytes(), of_path.as_bytes()).map_err(|e| Error::filesystem(&e))
}
