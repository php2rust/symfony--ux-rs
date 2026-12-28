//! Port of `Symfony\UX\Css\Tests\Golden\PandaExpectationsTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaExpectationsTest.php

use std::fs;

use crate::fixtures;
use crate::golden::panda_expectations::PandaExpectations;

#[test]
fn testDumpIsSortedAndLoadsBack() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let reason = |id: &str, reason: &str| (id.to_owned(), reason.to_owned());
    PandaExpectations {
        passing: ["b", "a"].map(str::to_owned).into(),
        skipped: [reason("z", "later"), reason("y", "it's out of v1")].into(),
    }
    .dump(file.path());
    let expectations = PandaExpectations::load(file.path());

    assert_eq!(Vec::from_iter(&expectations.passing), ["a", "b"]);
    assert_eq!(
        Vec::from_iter(expectations.skipped.clone()),
        [reason("y", "it's out of v1"), reason("z", "later")]
    );
    assert!(expectations.must_pass("a"));
    assert!(!expectations.must_pass("y"));
    assert_eq!(expectations.skip_reason("z"), Some("later"));
    assert_eq!(expectations.skip_reason("a"), None);
}

#[test]
fn testDumpingTheCommittedExpectationsLeavesThemUnchanged() {
    let committed = fixtures().join("panda/expectations.php");
    let file = tempfile::NamedTempFile::new().unwrap();
    PandaExpectations::load(&committed).dump(file.path());
    // a checkout on Windows may have CRLF line ends
    let read = |path| fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    assert_eq!(read(file.path()), read(&committed));
}
