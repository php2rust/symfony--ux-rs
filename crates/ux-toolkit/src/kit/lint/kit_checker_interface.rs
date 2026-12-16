//! `KitCheckerInterface`: one check of the kit linter.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/KitCheckerInterface.php

use std::fmt::Debug;

use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::LintIssue;

/// `interface KitCheckerInterface`.
pub trait KitCheckerInterface: Debug {
    /// `check($kit)`: the issues found, in order.
    ///
    /// # Errors
    ///
    /// The errors of reading the kit's files.
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>>;
}
