//! Upstream: symfony/ux-toolkit tests/Dependency/ImportmapPackageDependencyTest.php

use symfony_ux_toolkit::dependency::ImportmapPackageDependency;

#[test]
fn testShouldBeInstantiable() {
    let dependency = ImportmapPackageDependency::new("react");
    assert_eq!(dependency.package, "react");
    assert_eq!(dependency.to_debug(), "Importmap package \"react\"");
    assert_eq!(dependency.to_string(), "react");

    let dependency = ImportmapPackageDependency::new("bootstrap/dist/css/bootstrap.min.css");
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
