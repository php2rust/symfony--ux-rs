//! Upstream: symfony/ux-toolkit tests/Dependency/NpmPackageDependencyTest.php

use symfony_ux_toolkit::dependency::{ConstraintVersion, NpmPackageDependency};

use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testShouldBeInstantiable() {
    let dependency = NpmPackageDependency::new("react", None).unwrap();
    assert_eq!(dependency.name, "react");
    assert_eq!(dependency.constraint_version, None);
    assert_eq!(dependency.to_debug(), "NPM package \"react\"");
    assert_eq!(dependency.to_string(), "react");

    let dependency =
        NpmPackageDependency::new("react", Some(ConstraintVersion::new("^18.0.0").unwrap()))
            .unwrap();
    assert_eq!(dependency.name, "react");
    assert_eq!(dependency.to_debug(), "NPM package \"react@^18.0.0\"");
    assert_eq!(dependency.to_string(), "react@^18.0.0");
}

#[test]
fn testShouldFailIfPackageNameIsInvalid() {
    assert_error(
        NpmPackageDependency::new("/foo", None),
        INVALID_ARGUMENT,
        "Invalid NPM package name \"/foo\".",
    );
}
