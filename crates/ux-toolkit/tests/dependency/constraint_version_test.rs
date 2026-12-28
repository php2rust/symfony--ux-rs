//! Upstream: symfony/ux-toolkit tests/Dependency/ConstraintVersionTest.php

use rstest::rstest;
use symfony_ux_toolkit::dependency::ConstraintVersion;

use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testCanBeInstantiated() {
    assert_eq!(
        ConstraintVersion::new("1.2.3").unwrap().to_string(),
        "1.2.3"
    );
}

#[rstest]
#[case("1.2.2", true)]
#[case("1.2.4", false)]
#[case("1.1.99", true)]
#[case("1.2.3", false)]
#[case("0.99.99", true)]
#[case("2.0.0", false)]
fn testCanBeCompared(#[case] other: &str, #[case] higher: bool) {
    assert_eq!(
        ConstraintVersion::new("1.2.3")
            .unwrap()
            .is_higher_than(&ConstraintVersion::new(other).unwrap()),
        higher
    );
}

#[rstest]
#[case("^1 --no-plugins")]
#[case("1; id")]
#[case("1\r2")]
#[case("</><fg=black>1")]
fn testCannotBeInstantiatedWithInvalidVersion(#[case] value: &str) {
    assert_error(
        ConstraintVersion::new(value),
        INVALID_ARGUMENT,
        "Invalid constraint version",
    );
}
