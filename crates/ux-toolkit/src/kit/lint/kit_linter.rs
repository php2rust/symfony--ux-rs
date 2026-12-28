//! `KitLinter`: runs checkers over a kit.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/KitLinter.php

use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::{
    AttributesDefaultsChecker, ComponentDocChecker, ComposerSymbolChecker,
    CopyFilesExistenceChecker, CopyFilesOverwriteChecker, CopyFilesPlaceholderChecker,
    DocHeadingLevelChecker, JsImportChecker, MissingRecipeManifestChecker, RecipeReferenceChecker,
    StimulusControllerChecker, StimulusControllerDocChecker,
};
use crate::kit::lint::{KitCheckerInterface, LintReport};

/// `final class KitLinter`.
#[derive(Debug)]
pub struct KitLinter {
    checkers: Vec<Box<dyn KitCheckerInterface>>,
}

impl KitLinter {
    /// `new KitLinter($checkers)`: every built-in checker when `checkers`
    /// is empty.
    pub fn new(checkers: Vec<Box<dyn KitCheckerInterface>>) -> Self {
        let checkers = if checkers.is_empty() {
            vec![
                Box::new(MissingRecipeManifestChecker) as Box<dyn KitCheckerInterface>,
                Box::new(CopyFilesExistenceChecker),
                Box::new(CopyFilesPlaceholderChecker),
                Box::new(CopyFilesOverwriteChecker),
                Box::new(RecipeReferenceChecker),
                Box::new(StimulusControllerChecker),
                Box::new(StimulusControllerDocChecker),
                Box::new(JsImportChecker),
                Box::new(ComposerSymbolChecker),
                Box::new(ComponentDocChecker::new()),
                Box::new(AttributesDefaultsChecker),
                Box::new(DocHeadingLevelChecker),
            ]
        } else {
            checkers
        };
        Self { checkers }
    }

    /// `lint($kit)`.
    ///
    /// # Errors
    ///
    /// The errors of the checkers.
    pub fn lint(&self, kit: &Kit) -> Result<LintReport> {
        let mut report = LintReport::new();
        for checker in &self.checkers {
            for issue in checker.check(kit)? {
                report.add(issue);
            }
        }
        Ok(report)
    }
}
