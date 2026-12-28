//! Upstream: symfony/ux-toolkit tests/Dependency/ImportmapPackageDependencyTest.php

use rstest::rstest;
use symfony_ux_toolkit::dependency::{ConstraintVersion, ImportmapPackageDependency};

use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testShouldBeInstantiable() {
    let dependency = ImportmapPackageDependency::new("react", None).unwrap();
    assert_eq!(dependency.package, "react");
    assert_eq!(dependency.to_debug(), "Importmap package \"react\"");
    assert_eq!(dependency.to_string(), "react");

    let dependency =
        ImportmapPackageDependency::new("bootstrap/dist/css/bootstrap.min.css", None).unwrap();
    assert_eq!(dependency.package, "bootstrap/dist/css/bootstrap.min.css");
    assert_eq!(
        dependency.to_debug(),
        "Importmap package \"bootstrap/dist/css/bootstrap.min.css\""
    );
    assert_eq!(
        dependency.to_string(),
        "bootstrap/dist/css/bootstrap.min.css"
    );
}

#[test]
fn testShouldAppendTheConstraintVersion() {
    let dependency = ImportmapPackageDependency::new(
        "flowbite/dist/flowbite.min.css",
        Some(ConstraintVersion::new("^4").unwrap()),
    )
    .unwrap();

    assert_eq!(dependency.package, "flowbite/dist/flowbite.min.css");
    assert_eq!(
        dependency.to_debug(),
        "Importmap package \"flowbite/dist/flowbite.min.css@^4\""
    );
    assert_eq!(dependency.to_string(), "flowbite/dist/flowbite.min.css@^4");
}

#[rstest]
#[case("react; id")]
#[case("<fg=black>react</>")]
#[case("react\r")]
fn testShouldRejectInvalidPackage(#[case] package: &str) {
    assert_error(
        ImportmapPackageDependency::new(package, None),
        INVALID_ARGUMENT,
        "Invalid importmap package name",
    );
}
