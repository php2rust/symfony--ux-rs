//! `Symfony\UX\Toolkit\Kit\Lint\Checker`: the built-in checks, and the
//! file walking they share.
//!
//! Upstream: none

pub mod attributes_defaults_checker;
pub mod component_doc_checker;
pub mod composer_symbol_checker;
pub mod copy_files_existence_checker;
pub mod copy_files_overwrite_checker;
pub mod copy_files_placeholder_checker;
pub mod doc_checker;
pub mod doc_heading_level_checker;
pub mod js_import_checker;
pub mod missing_recipe_manifest_checker;
pub mod recipe_reference_checker;
pub mod stimulus_controller_checker;
pub mod stimulus_controller_doc_checker;

use std::fs;

pub use attributes_defaults_checker::AttributesDefaultsChecker;
pub use component_doc_checker::ComponentDocChecker;
pub use composer_symbol_checker::ComposerSymbolChecker;
pub use copy_files_existence_checker::CopyFilesExistenceChecker;
pub use copy_files_overwrite_checker::CopyFilesOverwriteChecker;
pub use copy_files_placeholder_checker::CopyFilesPlaceholderChecker;
pub use doc_checker::DocChecker;
pub use doc_heading_level_checker::DocHeadingLevelChecker;
pub use js_import_checker::JsImportChecker;
pub use missing_recipe_manifest_checker::MissingRecipeManifestChecker;
pub use recipe_reference_checker::RecipeReferenceChecker;
pub use stimulus_controller_checker::StimulusControllerChecker;
pub use stimulus_controller_doc_checker::StimulusControllerDocChecker;
use symfony_finder::Finder;

use crate::exception::{Error, Result};
use crate::kit::lint::{LintIssue, LintSeverity};
use crate::regex;

/// `is_dir($path)`.
pub(crate) fn is_dir(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_dir())
}

/// One file a [`Finder`] found: its path relative to the searched
/// directory, its file name and its contents.
pub(crate) struct FoundFile {
    pub(crate) relative_pathname: String,
    pub(crate) filename: String,
    pub(crate) contents: String,
}

/// `new Finder()->in($dir)->files()->name($patterns)` (sorted by name when
/// `sort` is set), read.
pub(crate) fn find_files(dir: &str, patterns: &[&str], sort: bool) -> Result<Vec<FoundFile>> {
    let mut finder = Finder::new();
    finder
        .r#in(dir)
        .map_err(|e| Error::finder(&e))?
        .files()
        .name(patterns.to_vec());
    if sort {
        finder.sort_by_name(false);
    }
    let mut found = Vec::new();
    for file in finder.get_iterator().map_err(|e| Error::finder(&e))? {
        let file = file.map_err(|e| Error::finder(&e))?;
        let contents = file.get_contents().map_err(|e| Error::finder(&e))?;
        found.push(FoundFile {
            relative_pathname: String::from_utf8_lossy(file.get_relative_pathname()).into_owned(),
            filename: String::from_utf8_lossy(file.get_filename()).into_owned(),
            contents: String::from_utf8_lossy(&contents).into_owned(),
        });
    }
    Ok(found)
}

/// The `checkDescription()` of the doc checkers: a description must be
/// there, start with a capital letter and end with a period.
pub(crate) fn check_description(
    recipe: &str,
    file: &str,
    category: &str,
    subject: &str,
    description: &str,
) -> Vec<LintIssue> {
    let issue = |message: String| {
        LintIssue::new(
            LintSeverity::Warning,
            category,
            message,
            Some(recipe),
            Some(file),
        )
    };
    if description.is_empty() {
        return vec![issue(format!("{subject} is missing a description."))];
    }
    let mut issues = Vec::new();
    if !regex::is_match("/^\\p{Lu}/u", description) {
        issues.push(issue(format!(
            "{subject} description must start with a capital letter."
        )));
    }
    if !description.ends_with('.') {
        issues.push(issue(format!(
            "{subject} description must end with a period."
        )));
    }
    issues
}
