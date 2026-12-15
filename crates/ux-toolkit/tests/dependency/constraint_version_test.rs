//! Upstream: symfony/ux-toolkit tests/Dependency/ConstraintVersionTest.php

use rstest::rstest;
use symfony_ux_toolkit::dependency::ConstraintVersion;

#[test]
fn testCanBeInstantiated() {
    assert_eq!(ConstraintVersion::new("1.2.3").to_string(), "1.2.3");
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
        ConstraintVersion::new("1.2.3").is_higher_than(&ConstraintVersion::new(other)),
        higher
    );
}
