//! Upstream: symfony/ux-toolkit tests/Kit/Lint/Checker/DocCheckerTest.php

use symfony_ux_toolkit::kit::lint::checker::DocChecker;
use symfony_ux_toolkit::kit::lint::{KitCheckerInterface, LintSeverity};
use symfony_ux_toolkit::kit::{Kit, KitManifest};
use symfony_ux_toolkit::recipe::{Recipe, RecipeType};

use crate::support::{recipe_manifest, test_dir};

#[test]
fn testFlagsOnlyRecipesWithoutDoc() {
    let dir = test_dir();
    let manifest = KitManifest::new("kit", "A kit", "MIT", "https://example.com").unwrap();
    let mut kit = Kit::new(dir.as_str(), manifest).unwrap();
    kit.add_recipe(
        Recipe::new(
            "with-doc",
            dir.as_str(),
            recipe_manifest(RecipeType::Component, "WithDoc"),
            Some("# Docs".to_owned()),
        )
        .unwrap(),
    )
    .unwrap();
    kit.add_recipe(
        Recipe::new(
            "without-doc",
            dir.as_str(),
            recipe_manifest(RecipeType::Component, "WithoutDoc"),
            None,
        )
        .unwrap(),
    )
    .unwrap();

    let issues = DocChecker.check(&kit).unwrap();

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, LintSeverity::Warning);
    assert_eq!(issues[0].category, "doc.missing");
    assert_eq!(issues[0].recipe.as_deref(), Some("without-doc"));
}
