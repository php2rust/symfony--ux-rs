//! `RecipeReferenceChecker`: a recipe dependency the kit does not have.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/RecipeReferenceChecker.php

use crate::dependency::Dependency;
use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};

/// `final class RecipeReferenceChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RecipeReferenceChecker;

impl KitCheckerInterface for RecipeReferenceChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            for dependency in &recipe.manifest.dependencies {
                let Dependency::Recipe(dependency) = dependency else {
                    continue;
                };
                if kit.get_recipe(&dependency.name, None).is_none() {
                    issues.push(LintIssue::new(
                        LintSeverity::Error,
                        "dependencies.recipe.unknown",
                        format!(
                            "Recipe dependency \"{}\" does not exist in this kit.",
                            dependency.name
                        ),
                        Some(&recipe.name),
                        None,
                    ));
                }
            }
        }
        Ok(issues)
    }
}
