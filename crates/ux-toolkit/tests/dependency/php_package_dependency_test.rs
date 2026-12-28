//! Upstream: symfony/ux-toolkit tests/Dependency/PhpPackageDependencyTest.php

use symfony_ux_toolkit::dependency::{ConstraintVersion, PhpPackageDependency};

use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testShouldBeInstantiable() {
    let dependency = PhpPackageDependency::new("twig/html-extra", None).unwrap();
    assert_eq!(dependency.name, "twig/html-extra");
    assert_eq!(dependency.constraint_version, None);
    assert_eq!(dependency.to_debug(), "PHP package \"twig/html-extra\"");
    assert_eq!(dependency.to_string(), "twig/html-extra");

    let dependency = PhpPackageDependency::new(
        "twig/html-extra",
        Some(ConstraintVersion::new("^3.2.1").unwrap()),
    )
    .unwrap();
    assert_eq!(dependency.name, "twig/html-extra");
    assert_eq!(
        dependency.to_debug(),
        "PHP package \"twig/html-extra:^3.2.1\""
    );
    assert_eq!(dependency.to_string(), "twig/html-extra:^3.2.1");
}

#[test]
fn testShouldFailIfPackageNameIsInvalid() {
    assert_error(
        PhpPackageDependency::new("/foo", None),
        INVALID_ARGUMENT,
        "Invalid PHP package name \"/foo\".",
    );
}
