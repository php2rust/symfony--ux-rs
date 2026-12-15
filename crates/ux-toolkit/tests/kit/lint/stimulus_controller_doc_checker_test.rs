//! Upstream: symfony/ux-toolkit tests/Kit/Lint/StimulusControllerDocCheckerTest.php

use symfony_ux_toolkit::kit::lint::checker::StimulusControllerDocChecker;
use symfony_ux_toolkit::kit::lint::{KitLinter, LintIssue, LintReport, LintSeverity};

use crate::support::load_fixture_kit;

fn lint_cases() -> LintReport {
    KitLinter::new(vec![Box::new(StimulusControllerDocChecker)])
        .lint(&load_fixture_kit("lint-stimulus-doc"))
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

/// The issues' messages, one per line.
fn messages(issues: &[LintIssue]) -> String {
    issues
        .iter()
        .map(|issue| issue.message.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Two issues of the given category, whose messages contain both needles.
#[track_caller]
fn assert_mismatches(file: &str, category: &str, needles: [&str; 2]) {
    let issues = issues_for_file(&lint_cases(), file);
    let messages = messages(&issues);

    assert_eq!(issues.len(), 2);
    for issue in &issues {
        assert_eq!(issue.category, category);
    }
    for needle in needles {
        assert!(
            messages.contains(needle),
            "{messages:?} does not contain {needle:?}"
        );
    }
}

#[test]
fn testValidControllerProducesNoIssues() {
    assert_eq!(issues_for_file(&lint_cases(), "valid_controller.js"), []);
}

#[test]
fn testUndocumentedControllerIsNotReported() {
    // Documentation is opt-in: a controller with no tags at all must be left alone.
    assert_eq!(
        issues_for_file(&lint_cases(), "undocumented_controller.js"),
        []
    );
}

#[test]
fn testAllIssuesAreWarnings() {
    for issue in lint_cases().get_issues() {
        assert_eq!(issue.severity, LintSeverity::Warning);
    }
}

#[test]
fn testMismatchesAreReportedBothWays() {
    assert_mismatches(
        "mismatch_controller.js",
        "stimulus.value.mismatch",
        [
            "\"ghost\" is documented with `@value` but is not declared",
            "\"autoClose\" is declared in the controller but has no `@value",
        ],
    );
}

#[test]
fn testClassMismatchesAreReportedBothWays() {
    assert_mismatches(
        "class_conflict_controller.js",
        "stimulus.class.mismatch",
        [
            "\"ghost\" is documented with `@css-class` but is not declared",
            "\"loading\" is declared in the controller but has no `@css-class",
        ],
    );
}

#[test]
fn testOutletMismatchesAreReportedBothWays() {
    assert_mismatches(
        "outlet_conflict_controller.js",
        "stimulus.outlet.mismatch",
        [
            "\"ghost\" is documented with `@outlet` but is not declared",
            "\"flash\" is declared in the controller but has no `@outlet",
        ],
    );
}

#[test]
fn testBadDescriptionIsReported() {
    let issues = issues_for_file(&lint_cases(), "bad_description_controller.js");

    assert_eq!(issues.len(), 2);
    for issue in &issues {
        assert_eq!(issue.category, "stimulus.value.invalid");
    }
}

#[test]
fn testActionWithoutMatchingMethodIsReported() {
    let issues = issues_for_file(&lint_cases(), "orphan_action_controller.js");

    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].category, "stimulus.action.mismatch");
    assert!(issues[0].message.contains("\"save\""));
}
