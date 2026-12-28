//! Port of `Symfony\UX\Css\Tests\Golden\PandaGoldenTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaGoldenTest.php

use std::collections::HashSet;

use symfony_ux_css::exception::Error;

use crate::fixtures;
use crate::golden::panda_case_loader::PandaCaseLoader;
use crate::golden::panda_case_runner::{OUT_OF_SCOPE, PandaCaseRunner};
use crate::golden::panda_expectations::PandaExpectations;

/// The committed expectations.
fn expectations() -> PandaExpectations {
    PandaExpectations::load(&fixtures().join("panda/expectations.php"))
}

/// Upstream runs this test once for each case, and marks a case that is out
/// of scope, not ported or different from Panda as skipped or incomplete;
/// here each case that must pass is compared, and no case that upstream
/// does not list as passing may pass.
#[test]
fn testOutputIsIdenticalToPanda() {
    let expectations = expectations();
    let mut runner = PandaCaseRunner::default();
    let mut failures = Vec::new();
    let mut passed = 0;
    for case in PandaCaseLoader::cases() {
        if case.unsupported.is_some() || expectations.skip_reason(&case.id).is_some() {
            continue;
        }
        let must_pass = expectations.must_pass(&case.id);
        let actual = match runner.run(&case) {
            Ok(actual) => actual,
            Err(Error::Thrown { class, .. }) if !must_pass && class == OUT_OF_SCOPE => continue,
            Err(Error::UnsupportedStyle(_)) if !must_pass => continue,
            Err(e) => {
                failures.push(format!("{}: {e}", case.id));
                continue;
            }
        };
        if case.matches(&actual) {
            passed += 1;
            if !must_pass {
                failures.push(format!("{}: passes, but is not in the list", case.id));
            }
        } else if must_pass {
            failures.push(format!(
                "{}\nPanda source: {}\n--- expected\n{}\n--- actual\n{}",
                case.id,
                case.source_location(),
                case.normalize(case.expected_output()),
                case.normalize(&actual)
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} cases differ\n{}",
        failures.len(),
        failures.join("\n\n")
    );
    assert_eq!(passed, expectations.passing.len());
}

#[test]
fn testExpectationsOnlyReferenceRecordedCases() {
    let ids: HashSet<String> = PandaCaseLoader::cases()
        .into_iter()
        .map(|case| case.id)
        .collect();
    let expectations = expectations();
    let unknown: Vec<&String> = expectations
        .passing
        .iter()
        .chain(expectations.skipped.keys())
        .filter(|id| !ids.contains(*id))
        .collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}
