//! `LintReport`: the issues of a lint run.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/LintReport.php

use crate::kit::lint::{LintIssue, LintSeverity};

/// `final class LintReport`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LintReport {
    issues: Vec<LintIssue>,
}

impl LintReport {
    /// `new LintReport()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `add($issue)`.
    pub fn add(&mut self, issue: LintIssue) {
        self.issues.push(issue);
    }

    /// `getIssues()`.
    pub fn get_issues(&self) -> &[LintIssue] {
        &self.issues
    }

    /// `getErrors()`.
    pub fn get_errors(&self) -> Vec<&LintIssue> {
        self.of(LintSeverity::Error)
    }

    /// `getWarnings()`.
    pub fn get_warnings(&self) -> Vec<&LintIssue> {
        self.of(LintSeverity::Warning)
    }

    /// `getErrorCount()`.
    pub fn get_error_count(&self) -> usize {
        self.get_errors().len()
    }

    /// `getWarningCount()`.
    pub fn get_warning_count(&self) -> usize {
        self.get_warnings().len()
    }

    /// `hasErrors()`.
    pub fn has_errors(&self) -> bool {
        self.get_error_count() > 0
    }

    fn of(&self, severity: LintSeverity) -> Vec<&LintIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == severity)
            .collect()
    }
}
