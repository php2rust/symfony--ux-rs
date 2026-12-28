//! `ComposerSymbolChecker`: the Twig symbols a recipe's templates use
//! need their Composer packages declared, at a high enough version, and
//! a declared package should be used.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/ComposerSymbolChecker.php

use crate::dependency::{ConstraintVersion, Dependency, PhpPackageDependency};
use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::{find_files, is_dir};
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::php::version_compare;
use crate::recipe::recipe::join;
use crate::regex;

/// Twig symbol => [Composer package => minimum version enabling it (`None` = any version)].
///
/// All packages listed for a symbol are required together (AND): the symbol is satisfied
/// only when every one is declared at a compatible version. The html_* filters ship in
/// twig/html-extra (which gates their version), but also need twig/extra-bundle to
/// register the extension in a Symfony application.
///
/// Symbols are literal substrings searched in template contents (no regex).
/// A Composer package and the minimum version a symbol needs (`None` = any version).
type Requirement = (&'static str, Option<&'static str>);

const REQUIRES: &[(&str, &[Requirement])] = &[
    (
        "html_cva",
        &[
            ("twig/extra-bundle", None),
            ("twig/html-extra", Some("3.12")),
        ],
    ),
    (
        "html_classes",
        &[("twig/extra-bundle", None), ("twig/html-extra", None)],
    ),
    (
        "html_attr_type",
        &[
            ("twig/extra-bundle", None),
            ("twig/html-extra", Some("3.24")),
        ],
    ),
    (
        "html_attr_merge",
        &[
            ("twig/extra-bundle", None),
            ("twig/html-extra", Some("3.24")),
        ],
    ),
    (
        "html_attr(",
        &[
            ("twig/extra-bundle", None),
            ("twig/html-extra", Some("3.24")),
        ],
    ),
    (
        "tailwind_merge",
        &[("tales-from-a-dev/twig-tailwind-extra", None)],
    ),
    (
        "tailwind_classes",
        &[
            ("tales-from-a-dev/twig-tailwind-extra", Some("1.3")),
            ("twig/html-extra", Some("3.24")),
            ("symfony/ux-twig-component", Some("3.5")),
        ],
    ),
    (
        "format_date",
        &[("twig/extra-bundle", None), ("twig/intl-extra", None)],
    ),
    ("ux_icon", &[("symfony/ux-icons", None)]),
    ("<twig:ux:icon", &[("symfony/ux-icons", None)]),
    ("<twig:ux:map", &[("symfony/ux-map", None)]),
    ("provide(", &[("symfony/ux-twig-component", Some("3.1"))]),
    ("inject(", &[("symfony/ux-twig-component", Some("3.1"))]),
];

/// `final class ComposerSymbolChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ComposerSymbolChecker;

impl KitCheckerInterface for ComposerSymbolChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            let templates_dir = join(&[&recipe.absolute_path, "templates"])?;
            let used_symbols = if is_dir(&templates_dir) {
                extract_used_symbols(&templates_dir)?
            } else {
                Vec::new()
            };

            let mut declared: Vec<(&str, &PhpPackageDependency)> = Vec::new();
            for dependency in &recipe.manifest.dependencies {
                if let Dependency::PhpPackage(dependency) = dependency {
                    if let Some(entry) = declared
                        .iter_mut()
                        .find(|(name, _)| *name == dependency.name)
                    {
                        entry.1 = dependency;
                    } else {
                        declared.push((&dependency.name, dependency));
                    }
                }
            }

            // Packages required by at least one used symbol.
            let mut required_packages: Vec<&str> = Vec::new();
            for (symbol, _) in &used_symbols {
                for (package, _) in requirements(symbol) {
                    if !required_packages.contains(package) {
                        required_packages.push(package);
                    }
                }
            }

            for (package, _) in &declared {
                let symbols = symbols_requiring(package);
                if symbols.is_empty() {
                    continue;
                }
                if !required_packages.contains(package) {
                    issues.push(LintIssue::new(
                        LintSeverity::Warning,
                        "composer.declared-but-unused",
                        format!(
                            "Composer dependency \"{package}\" is declared but none of its known symbols ({}) appear in templates.",
                            symbols.join(", ")
                        ),
                        Some(&recipe.name),
                        None,
                    ));
                }
            }

            for (symbol, file) in &used_symbols {
                let requirements = requirements(symbol);
                let missing: Vec<&str> = requirements
                    .iter()
                    .map(|(package, _)| *package)
                    .filter(|package| !declared.iter().any(|(name, _)| name == package))
                    .collect();
                if !missing.is_empty() {
                    issues.push(LintIssue::new(
                        LintSeverity::Warning,
                        "composer.symbol-undeclared",
                        format!(
                            "Template uses Twig symbol \"{symbol}\" but its required Composer dependencies are not all declared: {}.",
                            missing.join(", ")
                        ),
                        Some(&recipe.name),
                        Some(file),
                    ));
                    continue;
                }

                let offending = insufficient_versions(requirements, &declared);
                if !offending.is_empty() {
                    issues.push(LintIssue::new(
                        LintSeverity::Warning,
                        "composer.symbol-version-insufficient",
                        format!(
                            "Template uses Twig symbol \"{symbol}\" but a required Composer dependency is below its minimum version: {}.",
                            offending.join("; ")
                        ),
                        Some(&recipe.name),
                        Some(file),
                    ));
                }
            }
        }
        Ok(issues)
    }
}

fn requirements(symbol: &str) -> &'static [Requirement] {
    REQUIRES
        .iter()
        .find(|(s, _)| *s == symbol)
        .map_or(&[], |(_, requirements)| requirements)
}

/// Symbol to the first file where it was found, in the order of
/// [`REQUIRES`] as the first file shows them.
fn extract_used_symbols(templates_dir: &str) -> Result<Vec<(&'static str, String)>> {
    let mut used: Vec<(&'static str, String)> = Vec::new();
    for file in find_files(templates_dir, &["*.html.twig"], false)? {
        for (symbol, _) in REQUIRES {
            if used.iter().any(|(s, _)| s == symbol) {
                continue;
            }
            if file.contents.contains(symbol) {
                used.push((symbol, file.relative_pathname.clone()));
            }
        }
    }
    Ok(used)
}

/// The symbols that list the given package among their requirements.
fn symbols_requiring(package: &str) -> Vec<&'static str> {
    REQUIRES
        .iter()
        .filter(|(_, packages)| packages.iter().any(|(p, _)| *p == package))
        .map(|(symbol, _)| *symbol)
        .collect()
}

/// Extract the lowest version a Composer constraint can accept. Best-effort: takes the
/// first version-looking token from the constraint string. Handles "^X.Y", "~X.Y.Z",
/// ">=X.Y", "X.Y.*", "X.Y.Z", "X.Y || X.Z". Returns `None` when no version is found.
fn constraint_min_version(constraint: Option<&ConstraintVersion>) -> Option<String> {
    let constraint = constraint?.to_string();
    regex::first("/\\d+(?:\\.\\d+)*/", &constraint).map(|matches| matches.get(0).to_owned())
}

/// The `"package:constraint" (need >=X)` entries of the required packages
/// whose declared constraint accepts a version below the one the symbol
/// needs.
fn insufficient_versions(
    requirements: &[Requirement],
    declared: &[(&str, &PhpPackageDependency)],
) -> Vec<String> {
    let mut offending = Vec::new();
    for (package, since) in requirements {
        let Some(since) = since else {
            continue;
        };
        let Some((_, dependency)) = declared.iter().find(|(name, _)| name == package) else {
            continue;
        };
        let declared_min = constraint_min_version(dependency.constraint_version.as_ref());
        if let Some(declared_min) = declared_min
            && version_compare(declared_min.as_bytes(), since.as_bytes()) < 0
        {
            let constraint = dependency
                .constraint_version
                .as_ref()
                .map_or_else(String::new, ToString::to_string);
            offending.push(format!("\"{package}:{constraint}\" (need >={since})"));
        }
    }
    offending
}
