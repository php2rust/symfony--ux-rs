//! `LintIssue`: one problem a checker found in a kit.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/LintIssue.php

use crate::kit::lint::LintSeverity;

/// `final class LintIssue`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintIssue {
    /// `$severity`.
    pub severity: LintSeverity,
    /// `$category`.
    pub category: String,
    /// `$message`.
    pub message: String,
    /// `$recipe`.
    pub recipe: Option<String>,
    /// `$file`, with forward slashes.
    pub file: Option<String>,
}

impl LintIssue {
    /// `new LintIssue($severity, $category, $message, $recipe, $file)`.
    pub fn new(
        severity: LintSeverity,
        category: impl Into<String>,
        message: impl Into<String>,
        recipe: Option<&str>,
        file: Option<&str>,
    ) -> Self {
        Self {
            severity,
            category: category.into(),
            message: message.into(),
            recipe: recipe.map(str::to_owned),
            // Normalize to forward slashes so reports are identical on Windows and Unix.
            file: file.map(|file| file.replace('\\', "/")),
        }
    }
}
