//! Upstream: symfony/ux-toolkit tests/Dependency/RecipeDependencyTest.php

use symfony_ux_toolkit::dependency::RecipeDependency;

#[test]
fn testShouldBeInstantiable() {
    let dependency = RecipeDependency::new("Table");
    assert_eq!(dependency.name, "Table");
    assert_eq!(dependency.to_debug(), "Recipe \"Table\"");
    assert_eq!(dependency.to_string(), "Table");
}
