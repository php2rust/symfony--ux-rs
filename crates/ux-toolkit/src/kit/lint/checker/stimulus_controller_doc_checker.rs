//! `StimulusControllerDocChecker`: the docblock tags of a documented
//! Stimulus controller must match what it declares.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/StimulusControllerDocChecker.php

use crate::component::StimulusControllerSource;
use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::{check_description, find_files, is_dir};
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::recipe::join;
use crate::regex;

const RE_BARE_TAG: &str = "/@(?P<tag>value|target|action|css-class|outlet)(?!\\h+[A-Za-z_$])/";

/// `final class StimulusControllerDocChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct StimulusControllerDocChecker;

impl KitCheckerInterface for StimulusControllerDocChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            let dir = join(&[&recipe.absolute_path, "assets/controllers"])?;
            if !is_dir(&dir) {
                continue;
            }
            for file in find_files(&dir, &["*_controller.js"], true)? {
                issues.extend(check_file(
                    &recipe.name,
                    &format!("assets/controllers/{}", file.relative_pathname),
                    &file.contents,
                ));
            }
        }
        Ok(issues)
    }
}

fn check_file(recipe: &str, file: &str, contents: &str) -> Vec<LintIssue> {
    let controller = StimulusControllerSource::new(contents);
    let tags = controller.tags();

    // Opt-in: nothing documented, nothing to enforce.
    if tags.is_empty() {
        return Vec::new();
    }

    let mut issues = Vec::new();
    if regex::is_match(RE_BARE_TAG, contents) {
        issues.push(issue(
            recipe,
            file,
            "stimulus.doc.invalid",
            "A `@value`/`@target`/`@action`/`@css-class`/`@outlet` tag must be written as `@<tag> <name> <Description.>`.".to_owned(),
        ));
    }

    let values: Vec<String> = controller.values().into_iter().map(|v| v.name).collect();
    issues.extend(check_group(
        recipe,
        file,
        "value",
        "Value",
        &tags.value,
        &values,
    ));
    issues.extend(check_group(
        recipe,
        file,
        "target",
        "Target",
        &tags.target,
        &controller.targets(),
    ));
    issues.extend(check_group(
        recipe,
        file,
        "class",
        "Class",
        &tags.class,
        &controller.classes(),
    ));
    issues.extend(check_group(
        recipe,
        file,
        "outlet",
        "Outlet",
        &tags.outlet,
        &controller.outlets(),
    ));

    for (name, description) in &tags.action {
        if !has_method(contents, name) {
            issues.push(issue(
                recipe,
                file,
                "stimulus.action.mismatch",
                format!(
                    "Action \"{name}\" is documented with `@action` but no matching method is defined on the controller."
                ),
            ));
        }
        issues.extend(check_description(
            recipe,
            file,
            "stimulus.action.invalid",
            &format!("Action \"{name}\""),
            description,
        ));
    }

    issues
}

fn check_group(
    recipe: &str,
    file: &str,
    tag: &str,
    label: &str,
    documented: &[(String, String)],
    declared: &[String],
) -> Vec<LintIssue> {
    // The internal `class` group is written as `@css-class` in docblocks (avoiding JSDoc's `@class`); the slug stays `class`.
    let doc_tag = if tag == "class" { "css-class" } else { tag };
    let mut issues = Vec::new();

    for (name, description) in documented {
        if !declared.contains(name) {
            issues.push(issue(
                recipe,
                file,
                &format!("stimulus.{tag}.mismatch"),
                format!(
                    "{label} \"{name}\" is documented with `@{doc_tag}` but is not declared in the controller."
                ),
            ));
        }
        issues.extend(check_description(
            recipe,
            file,
            &format!("stimulus.{tag}.invalid"),
            &format!("{label} \"{name}\""),
            description,
        ));
    }

    for name in declared {
        if !documented.iter().any(|(n, _)| n == name) {
            issues.push(issue(
                recipe,
                file,
                &format!("stimulus.{tag}.mismatch"),
                format!(
                    "{label} \"{name}\" is declared in the controller but has no `@{doc_tag} {name} ...` tag."
                ),
            ));
        }
    }

    issues
}

/// A method definition (`name(...) {`) or a function-valued class field (`name = () =>`,
/// `name = function`). Bare call-sites like `name()` are deliberately not matched, so an
/// `@action` whose method is only *called* (never defined) is still reported.
fn has_method(contents: &str, name: &str) -> bool {
    let name = preg_quote(name);
    regex::is_match(
        &format!(
            "/(?<![\\w.$#]){name}\\s*(?:\\([^)]*\\)\\s*\\{{|=\\s*(?:async\\s+)?(?:function\\b|\\([^)]*\\)\\s*=>))/"
        ),
        contents,
    )
}

/// `preg_quote($text, '/')`.
fn preg_quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len());
    for c in text.chars() {
        if ".\\+*?[^]$(){}=!<>|:-#/".contains(c) {
            quoted.push('\\');
        }
        if c == '\0' {
            quoted.push_str("\\000");
        } else {
            quoted.push(c);
        }
    }
    quoted
}

fn issue(recipe: &str, file: &str, category: &str, message: String) -> LintIssue {
    LintIssue::new(
        LintSeverity::Warning,
        category,
        message,
        Some(recipe),
        Some(file),
    )
}
