//! `ComponentDocChecker`: the doc comments of a component's props and
//! blocks must be there and well formed.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Lint/Checker/ComponentDocChecker.php

use crate::component::{
    Block, BlockDoc, ComponentDocScanner, PhpStanTypeValidator, Prop, PropsDeclaration,
    PropsDeclarationParser,
};
use crate::exception::Result;
use crate::kit::Kit;
use crate::kit::lint::checker::{check_description, find_files, is_dir};
use crate::kit::lint::{KitCheckerInterface, LintIssue, LintSeverity};
use crate::recipe::recipe::join;

/// `final class ComponentDocChecker`.
#[derive(Debug, Default)]
pub struct ComponentDocChecker {
    props_declaration_parser: PropsDeclarationParser,
    scanner: ComponentDocScanner,
    type_validator: PhpStanTypeValidator,
}

impl ComponentDocChecker {
    /// `new ComponentDocChecker()`.
    pub fn new() -> Self {
        Self::default()
    }

    fn check_file(&self, recipe: &str, file: &str, contents: &str) -> Vec<LintIssue> {
        let declaration = self.props_declaration_parser.parse(contents);
        let blocks = self.scanner.scan_blocks(contents);

        // Nothing declared or rendered: nothing to check (e.g. a static partial).
        if declaration.is_none() && blocks.used.is_empty() {
            return Vec::new();
        }

        let mut issues = self.check_props(recipe, file, declaration.as_ref());
        issues.extend(check_blocks(recipe, file, &blocks.docs, &blocks.used));
        issues
    }

    fn check_props(
        &self,
        recipe: &str,
        file: &str,
        declaration: Option<&PropsDeclaration>,
    ) -> Vec<LintIssue> {
        let Some(declaration) = declaration else {
            return Vec::new();
        };

        let mut issues = Vec::new();
        for prop in &declaration.props {
            let Some(documentation) = prop.documentation.as_deref() else {
                issues.push(issue(
                    recipe,
                    file,
                    "component.prop.mismatch",
                    format!(
                        "Prop \"{}\" is declared in the props tag but has no `## <type> <description>` doc comment above it.",
                        prop.name
                    ),
                ));
                continue;
            };

            let (r#type, description) =
                ComponentDocScanner::split_type_and_description(documentation);
            if let Err(e) = Prop::new(
                prop.name.as_str(),
                r#type.as_str(),
                description.as_str(),
                None,
            ) && e.is_a("InvalidArgumentException")
            {
                issues.push(issue(
                    recipe,
                    file,
                    "component.prop.invalid",
                    e.message().to_owned(),
                ));
            }
            if !self.type_validator.is_valid(&r#type) {
                issues.push(issue(
                    recipe,
                    file,
                    "component.prop.invalid",
                    format!(
                        "Prop \"{}\" has an invalid type \"{type}\": it must be a valid PHPDoc/PHPStan type with no spaces.",
                        prop.name,
                        r#type = r#type
                    ),
                ));
            }
            issues.extend(check_description(
                recipe,
                file,
                "component.prop.invalid",
                &format!("Prop \"{}\"", prop.name),
                &description,
            ));
        }
        issues
    }
}

impl KitCheckerInterface for ComponentDocChecker {
    fn check(&self, kit: &Kit) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();
        for recipe in kit.get_recipes(None) {
            let templates_dir = join(&[&recipe.absolute_path, "templates"])?;
            if !is_dir(&templates_dir) {
                continue;
            }
            for file in find_files(&templates_dir, &["*.html.twig"], true)? {
                issues.extend(self.check_file(
                    &recipe.name,
                    &file.relative_pathname,
                    &file.contents,
                ));
            }
        }
        Ok(issues)
    }
}

fn check_blocks(
    recipe: &str,
    file: &str,
    block_docs: &[BlockDoc],
    used_blocks: &[String],
) -> Vec<LintIssue> {
    let mut issues = Vec::new();
    let mut documented_names: Vec<&str> = Vec::new();

    for block in block_docs {
        let name = block.name.as_str();
        if documented_names.contains(&name) {
            continue;
        }
        documented_names.push(name);

        if let Err(e) = Block::new(name, block.description.as_str())
            && e.is_a("InvalidArgumentException")
        {
            issues.push(issue(
                recipe,
                file,
                "component.block.invalid",
                e.message().to_owned(),
            ));
        }
        issues.extend(check_description(
            recipe,
            file,
            "component.block.invalid",
            &format!("Block \"{name}\""),
            &block.description,
        ));
    }

    for used_name in used_blocks {
        if !documented_names.contains(&used_name.as_str()) {
            issues.push(issue(
                recipe,
                file,
                "component.block.mismatch",
                format!(
                    "Block \"{used_name}\" is rendered in the template but has no `{{## ... #}}` doc comment above it."
                ),
            ));
        }
    }

    issues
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
