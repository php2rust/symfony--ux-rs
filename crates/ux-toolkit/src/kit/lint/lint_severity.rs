//! `LintSeverity`: how bad a lint issue is.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/LintSeverity.php

/// `enum LintSeverity: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LintSeverity {
    /// `Error = 'error'`.
    Error,
    /// `Warning = 'warning'`.
    Warning,
}

impl LintSeverity {
    /// `->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}
