//! `StimulusControllerChecker`: a template that uses a Stimulus
//! controller the recipe (or its recipe dependencies) does not ship.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/StimulusControllerChecker.php

use crate::component::StimulusController;
use crate::component::component_doc_scanner::php_trim;
use crate::dependency::Dependency;
use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::{find_files, is_dir};
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::Recipe;
use crate::recipe::recipe::join;
use crate::regex;

/// Controllers provided by the framework/ecosystem rather than shipped by a recipe
/// (e.g. Symfony's `csrf-protection` controller from symfony/stimulus-bundle).
const KNOWN_EXTERNAL_CONTROLLERS: &[&str] = &["csrf-protection"];

/// `final class StimulusControllerChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct StimulusControllerChecker;

impl KitCheckerInterface for StimulusControllerChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            let templates_dir = join(&[&recipe.absolute_path, "templates"])?;
            if !is_dir(&templates_dir) {
                continue;
            }

            let controller_names = extract_controller_names(&templates_dir)?;
            if controller_names.is_empty() {
                continue;
            }

            let mut shipped_controllers = list_shipped_controllers(recipe)?;
            for dependency in &recipe.manifest.dependencies {
                let Dependency::Recipe(dependency) = dependency else {
                    continue;
                };
                let Some(dependency_recipe) = kit.get_recipe(&dependency.name, None) else {
                    continue;
                };
                shipped_controllers.extend(list_shipped_controllers(dependency_recipe)?);
            }

            for (controller_name, file) in controller_names {
                if KNOWN_EXTERNAL_CONTROLLERS.contains(&controller_name.as_str())
                    || shipped_controllers.contains(&controller_name)
                {
                    continue;
                }
                issues.push(LintIssue::new(
                    LintSeverity::Warning,
                    "stimulus.controller.missing",
                    format!(
                        "Template references Stimulus controller \"{controller_name}\" but no matching file \"assets/controllers/{}\" was found in the recipe.",
                        StimulusController::filename(&controller_name)
                    ),
                    Some(&recipe.name),
                    Some(&file),
                ));
            }
        }
        Ok(issues)
    }
}

/// Controller name to the first file where it was found.
fn extract_controller_names(templates_dir: &str) -> Result<Vec<(String, String)>> {
    let mut names: Vec<(String, String)> = Vec::new();
    let patterns = [
        // Twig hash form: {'data-controller': 'foo'} or {"data-controller": "foo"}
        "/['\"]data-controller['\"]\\s*[:=]\\s*['\"]([^'\"]+)['\"]/",
        // HTML attribute form: data-controller="foo"
        "/data-controller\\s*=\\s*['\"]([^'\"]+)['\"]/",
    ];

    for file in find_files(templates_dir, &["*.html.twig"], false)? {
        for pattern in patterns {
            for found in regex::all(pattern, &file.contents) {
                for name in regex::split("/\\s+/", php_trim(found.get(1)), 0) {
                    if name.is_empty() || names.iter().any(|(n, _)| *n == name) {
                        continue;
                    }
                    names.push((name, file.relative_pathname.clone()));
                }
            }
        }
    }
    Ok(names)
}

fn list_shipped_controllers(recipe: &Recipe) -> Result<Vec<String>> {
    let dir = join(&[&recipe.absolute_path, "assets/controllers"])?;
    if !is_dir(&dir) {
        return Ok(Vec::new());
    }
    Ok(find_files(&dir, &["*_controller.js"], false)?
        .iter()
        .map(|file| StimulusController::identifier(&file.filename))
        .collect())
}
