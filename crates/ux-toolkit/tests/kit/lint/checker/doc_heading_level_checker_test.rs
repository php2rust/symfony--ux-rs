//! Upstream: symfony/ux-toolkit tests/Kit/Lint/Checker/DocHeadingLevelCheckerTest.php

use std::collections::HashMap;

use symfony_ux_toolkit::kit::lint::checker::DocHeadingLevelChecker;
use symfony_ux_toolkit::kit::lint::{KitCheckerInterface, LintSeverity};
use symfony_ux_toolkit::kit::{Kit, KitManifest};
use symfony_ux_toolkit::recipe::{Recipe, RecipeType};

use crate::support::{recipe_manifest, test_dir};

#[test]
fn testRequiresASingleLeadingLevelOneHeading() {
    let dir = test_dir();
    let manifest = KitManifest::new("kit", "A kit", "MIT", "https://example.com").unwrap();
    let mut kit = Kit::new(dir.as_str(), manifest).unwrap();
    let mut add = |name: &str, title: &str, doc: &str| {
        kit.add_recipe(
            Recipe::new(
                name,
                dir.as_str(),
                recipe_manifest(RecipeType::Component, title),
                Some(doc.to_owned()),
            )
            .unwrap(),
        )
        .unwrap();
    };
    // Valid: opens with the title as the only level-1 heading; a `#` inside a fence is ignored.
    add(
        "ok",
        "Ok",
        "# Ok\n\n## Usage\n\n```md\n# not a heading\n```",
    );
    // Missing leading title: the first heading is level 2.
    add("no-title", "No Title", "## Usage\n\nSome text.");
    // A second level-1 heading in the body.
    add(
        "two-titles",
        "Two Titles",
        "# Two Titles\n\n## Usage\n\n# Oops",
    );

    let issues = DocHeadingLevelChecker.check(&kit).unwrap();

    assert_eq!(issues.len(), 2);

    let mut by_recipe = HashMap::new();
    for issue in &issues {
        assert_eq!(issue.severity, LintSeverity::Error);
        assert_eq!(issue.category, "doc.heading_level");
        by_recipe.insert(
            issue.recipe.clone().unwrap_or_default(),
            issue.message.clone(),
        );
    }

    assert!(by_recipe["no-title"].contains("open with its title"));
    assert!(by_recipe["two-titles"].contains("# Oops"));
}
