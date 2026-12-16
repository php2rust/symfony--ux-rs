//! `JsImportChecker`: scans recipe JS files for ES `import` statements and
//! verifies each non-relative package is declared as `npm` or `importmap`
//! dependency.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/JsImportChecker.php

use crate::dependency::Dependency;
use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::{find_files, is_dir};
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::recipe::join;
use crate::regex;

/// Implicit packages always available in a Symfony UX app — never warn for these.
const IMPLICIT_PACKAGES: &[&str] = &[
    "@hotwired/stimulus",
    "@hotwired/turbo",
    "@symfony/stimulus-bundle",
];

/// Inspired by Symfony `AssetMapper`'s `JavaScriptImportPathCompiler::IMPORT_PATTERN`: the first
/// two alternation arms swallow line comments and string literals so the import arms cannot
/// match inside them. Captures the raw spec; relative/absolute filtering happens afterwards.
const IMPORT_PATTERN: &str = r#"#
        ^\h*//.*$
    |
        '(?:[^'\\\n]|\\.)*+' | "(?:[^"\\\n]|\\.)*+"
    |
        (?:
            import\s*
                (?:
                    (?:\*\s*as\s+\w+|[\w\s{},*]+)\s*from\s*
                )?
        |
            export\s*
                (?:
                    \*(?:\s*as\s+\w+)?
                |
                    \{[^}]*+\}
                )
                \s*from\s*
        |
            \bimport\(
        |
            \brequire\(
        )
        \s*['"`]([^'"`\n]+)['"`]
    #mxu"#;

/// `final class JsImportChecker`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsImportChecker;

impl KitCheckerInterface for JsImportChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        // Kit-global dependencies are available to every recipe (e.g. a library installed once during the kit setup).
        let kit_declared = collect_declared_names(&kit.manifest.dependencies);

        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            let assets_dir = join(&[&recipe.absolute_path, "assets"])?;
            if !is_dir(&assets_dir) {
                continue;
            }

            let mut declared = kit_declared.clone();
            declared.extend(collect_declared_names(&recipe.manifest.dependencies));

            for file in find_files(&assets_dir, &["*.js", "*.ts", "*.mjs"], false)? {
                for package_name in extract_imports(&file.contents) {
                    if IMPLICIT_PACKAGES.contains(&package_name.as_str()) {
                        continue;
                    }
                    if is_declared(&package_name, &declared) {
                        continue;
                    }

                    issues.push(LintIssue::new(
                        LintSeverity::Warning,
                        "js.import.undeclared",
                        format!(
                            "JS import \"{package_name}\" is not declared in dependencies.npm or dependencies.importmap."
                        ),
                        Some(&recipe.name),
                        Some(&format!("assets/{}", file.relative_pathname)),
                    ));
                }
            }
        }
        Ok(issues)
    }
}

fn collect_declared_names(dependencies: &[Dependency]) -> Vec<&str> {
    dependencies
        .iter()
        .filter_map(|dependency| match dependency {
            Dependency::NpmPackage(dependency) => Some(dependency.name.as_str()),
            Dependency::ImportmapPackage(dependency) => Some(dependency.package.as_str()),
            Dependency::Recipe(_) | Dependency::PhpPackage(_) => None,
        })
        .collect()
}

fn extract_imports(contents: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for captures in regex::all(IMPORT_PATTERN, contents) {
        let spec = captures.get(1);
        if spec.is_empty() || spec.starts_with('.') || spec.starts_with('/') {
            continue;
        }
        let package = to_package_name(spec);
        if !seen.contains(&package) {
            seen.push(package);
        }
    }
    seen
}

fn to_package_name(spec: &str) -> String {
    if spec.starts_with('@') {
        return spec.splitn(3, '/').take(2).collect::<Vec<_>>().join("/");
    }
    spec.split('/').next().unwrap_or_default().to_owned()
}

fn is_declared(package_name: &str, declared: &[&str]) -> bool {
    let prefix = format!("{package_name}/");
    declared
        .iter()
        .any(|entry| *entry == package_name || entry.starts_with(&prefix))
}
