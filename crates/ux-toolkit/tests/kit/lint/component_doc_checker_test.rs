//! Upstream: symfony/ux-toolkit tests/Kit/Lint/ComponentDocCheckerTest.php

use symfony_ux_toolkit::kit::lint::checker::ComponentDocChecker;
use symfony_ux_toolkit::kit::lint::{KitLinter, LintIssue, LintReport, LintSeverity};

use crate::support::load_fixture_kit;

fn lint_cases() -> LintReport {
    KitLinter::new(vec![Box::new(ComponentDocChecker::new())])
        .lint(&load_fixture_kit("lint-component-doc"))
        .unwrap()
}

fn issues_for_file(report: &LintReport, file_needle: &str) -> Vec<LintIssue> {
    report
        .get_issues()
        .iter()
        .filter(|issue| {
            issue
                .file
                .as_deref()
                .is_some_and(|f| f.contains(file_needle))
        })
        .cloned()
        .collect()
}

#[test]
fn testValidComponentProducesNoIssues() {
    assert_eq!(issues_for_file(&lint_cases(), "Valid.html.twig"), []);
}

#[test]
fn testAllIssuesAreWarnings() {
    for issue in lint_cases().get_issues() {
        assert_eq!(issue.severity, LintSeverity::Warning);
    }
}

#[test]
fn testInvalidPropNameIsReported() {
    let issues = issues_for_file(&lint_cases(), "InvalidName.html.twig");

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].category, "component.prop.invalid");
    assert!(issues[0].message.contains("Bad_Name"));
}

#[test]
fn testInvalidPhpDocTypeIsReported() {
    let issues = issues_for_file(&lint_cases(), "InvalidType.html.twig");

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].category, "component.prop.invalid");
    assert!(issues[0].message.contains("string|array<string"));
}

#[test]
fn testDescriptionMustStartWithCapitalAndEndWithPeriod() {
    let issues = issues_for_file(&lint_cases(), "BadDescription.html.twig");

    assert_eq!(issues.len(), 2);
    for issue in &issues {
        assert_eq!(issue.category, "component.prop.invalid");
    }
}

#[test]
fn testDeclaredPropWithoutDocblockIsReported() {
    let issues = issues_for_file(&lint_cases(), "MissingDoc.html.twig");

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].category, "component.prop.mismatch");
    assert!(issues[0].message.contains("hidden"));
}

#[test]
fn testComponentWithPropsButNoDocblocksReportsEveryDeclaredProp() {
    let issues = issues_for_file(&lint_cases(), "NoDocblocks.html.twig");

    assert_eq!(issues.len(), 2);
    for issue in &issues {
        assert_eq!(issue.category, "component.prop.mismatch");
    }
    let messages = format!("{}{}", issues[0].message, issues[1].message);
    assert!(messages.contains("foo"));
    assert!(messages.contains("bar"));
}

#[test]
fn testValidBlockProducesNoIssues() {
    assert_eq!(issues_for_file(&lint_cases(), "ValidBlock.html.twig"), []);
}

#[test]
fn testBlockDescriptionMustEndWithPeriod() {
    let issues = issues_for_file(&lint_cases(), "BlockMissingPeriod.html.twig");

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].category, "component.block.invalid");
}

#[test]
fn testBlockUsedInTemplatebutNotDocumentedIsReported() {
    let issues = issues_for_file(&lint_cases(), "BlockUsedNotDocumented.html.twig");

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].category, "component.block.mismatch");
    assert!(issues[0].message.contains("content"));
}

#[test]
fn testBlockRenderedViaOuterBlocksIsRecognizedAsUsed() {
    assert_eq!(
        issues_for_file(&lint_cases(), "BlockViaOuterBlocks.html.twig"),
        []
    );
}
