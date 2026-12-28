//! Upstream: symfony/ux-toolkit tests/Kit/Lint/Checker/CopyFilesPlaceholderCheckerTest.php

use rstest::rstest;
use symfony_ux_toolkit::kit::lint::checker::CopyFilesPlaceholderChecker;
use symfony_ux_toolkit::kit::lint::{KitCheckerInterface, LintSeverity};
use symfony_ux_toolkit::kit::{Kit, KitManifest};
use symfony_ux_toolkit::recipe::{Recipe, RecipeManifest, RecipeType};

use crate::support::{fixture_kit_path, test_dir};

#[rstest]
#[case::placeholders(&[("templates/components/", "%COMPONENTS_DIR%/"), ("assets/controllers/", "%CONTROLLERS_DIR%/")], &[])]
#[case::parent_directories(&[("templates/", "templates/"), ("assets/", "assets/")], &["%COMPONENTS_DIR%", "%CONTROLLERS_DIR%"])]
#[case::default_directories(&[("templates/components/", "templates/components/"), ("assets/controllers/", "assets/controllers/")], &["%COMPONENTS_DIR%", "%CONTROLLERS_DIR%"])]
#[case::file_in_a_default_directory(&[("assets/controllers/widget_controller.js", "assets/controllers/widget_controller.js")], &["%CONTROLLERS_DIR%"])]
#[case::parent_directory_of_an_unrelated_directory(&[("assets/controllers/", "assets/scripts/")], &[])]
#[case::parent_directory_without_the_default_directory(&[("templates/components/", "templates/")], &[])]
fn testSuggestsAPlaceholderForADefaultDirectory(
    #[case] copy_files: &[(&str, &str)],
    #[case] expected_placeholders: &[&str],
) {
    let manifest = KitManifest::new("kit", "A kit", "MIT", "https://example.com").unwrap();
    let mut kit = Kit::new(test_dir(), manifest).unwrap();
    let copy_files = copy_files
        .iter()
        .map(|(source, destination)| ((*source).to_owned(), (*destination).to_owned()))
        .collect();
    kit.add_recipe(
        Recipe::new(
            "widget",
            fixture_kit_path("lint-broken/widget"),
            RecipeManifest::new(RecipeType::Component, "Widget", copy_files).unwrap(),
            None,
        )
        .unwrap(),
    )
    .unwrap();

    let issues = CopyFilesPlaceholderChecker.check(&kit).unwrap();

    assert_eq!(issues.len(), expected_placeholders.len());
    for (issue, placeholder) in issues.iter().zip(expected_placeholders) {
        // The first quoted placeholder of the message.
        let at = issue.message.find("\"%").unwrap();
        assert!(
            issue.message[at + 1..].starts_with(&format!("{placeholder}\"")),
            "{}",
            issue.message
        );
        assert_eq!(issue.severity, LintSeverity::Warning);
        assert_eq!(issue.category, "copy-files.placeholder");
        assert_eq!(issue.recipe.as_deref(), Some("widget"));
    }
}
