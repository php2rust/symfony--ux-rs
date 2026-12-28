//! Upstream: symfony/ux-toolkit tests/Kit/Lint/Checker/CopyFilesOverwriteCheckerTest.php

use symfony_ux_toolkit::kit::lint::checker::CopyFilesOverwriteChecker;
use symfony_ux_toolkit::kit::lint::{KitCheckerInterface, LintSeverity};

use crate::support::{KitFiles, load_fixture_kit};

#[test]
fn testReportsTheFilesInstalledOverAComponent() {
    let kit = load_fixture_kit("lint-copy-files-overwrite");

    let issues = CopyFilesOverwriteChecker.check(&kit).unwrap();

    // the "AppSidebar.html.twig" of both blocks is not reported
    let reported: Vec<(Option<&str>, Option<&str>)> = issues
        .iter()
        .map(|issue| (issue.recipe.as_deref(), issue.file.as_deref()))
        .collect();
    let file = Some("templates/components/DatePicker.html.twig");
    assert_eq!(
        reported,
        [
            (Some("date-range-picker"), file),
            (Some("sidebar-01"), file)
        ]
    );
    for issue in issues {
        assert_eq!(issue.severity, LintSeverity::Error);
        assert_eq!(issue.category, "copy-files.overwrite");
        assert_eq!(
            issue.message,
            r#""%COMPONENTS_DIR%/DatePicker.html.twig" is also installed by the "date-picker" recipe: installing both overwrites one of them."#
        );
    }
}

#[test]
fn testReportsTheFilesInstalledOverAKitFile() {
    let kit_files = KitFiles::new();

    let issues = CopyFilesOverwriteChecker.check(&kit_files.kit()).unwrap();

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, LintSeverity::Error);
    assert_eq!(issues[0].category, "copy-files.overwrite");
    assert_eq!(issues[0].recipe.as_deref(), Some("heading"));
    assert_eq!(
        issues[0].file.as_deref(),
        Some("assets/fonts/Inter-Regular.woff2")
    );
    assert_eq!(
        issues[0].message,
        r#""assets/fonts/Inter-Regular.woff2" is also installed by the kit: installing the recipe overwrites it."#
    );
}
