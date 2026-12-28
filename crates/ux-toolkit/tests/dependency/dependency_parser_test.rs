//! Upstream: symfony/ux-toolkit tests/Dependency/DependencyParserTest.php

use php_value::PhpArray;
use symfony_ux_toolkit::dependency::{
    ConstraintVersion, Dependency, DependencyParser, ImportmapPackageDependency,
    NpmPackageDependency, PhpPackageDependency, RecipeDependency,
};

use crate::support::{INVALID_ARGUMENT, assert_error, map, strings};

#[test]
fn testParseNullReturnsEmptyList() {
    assert_eq!(DependencyParser::parse(None, true).unwrap(), []);
    assert_eq!(DependencyParser::parse(None, false).unwrap(), []);
}

#[test]
fn testParseTypedDependencies() {
    let dependencies = DependencyParser::parse(
        Some(&map([
            (
                "composer",
                strings(&["tales-from-a-dev/twig-tailwind-extra:^1.0.0"]),
            ),
            (
                "npm",
                strings(&["tailwindcss@^4.0.0", "@tailwindplus/elements"]),
            ),
            (
                "importmap",
                strings(&[
                    "flowbite",
                    "flowbite/dist/flowbite.min.css@^4",
                    "@hotwired/stimulus",
                ]),
            ),
        ])),
        false,
    )
    .unwrap();

    assert_eq!(
        dependencies,
        [
            Dependency::PhpPackage(
                PhpPackageDependency::new(
                    "tales-from-a-dev/twig-tailwind-extra",
                    Some(ConstraintVersion::new("^1.0.0").unwrap())
                )
                .unwrap()
            ),
            Dependency::NpmPackage(
                NpmPackageDependency::new(
                    "tailwindcss",
                    Some(ConstraintVersion::new("^4.0.0").unwrap())
                )
                .unwrap()
            ),
            Dependency::NpmPackage(
                NpmPackageDependency::new("@tailwindplus/elements", None).unwrap()
            ),
            Dependency::ImportmapPackage(
                ImportmapPackageDependency::new("flowbite", None).unwrap()
            ),
            Dependency::ImportmapPackage(
                ImportmapPackageDependency::new(
                    "flowbite/dist/flowbite.min.css",
                    Some(ConstraintVersion::new("^4").unwrap())
                )
                .unwrap()
            ),
            Dependency::ImportmapPackage(
                ImportmapPackageDependency::new("@hotwired/stimulus", None).unwrap()
            ),
        ]
    );
}

#[test]
fn testParseRecipeWhenAllowed() {
    let dependencies =
        DependencyParser::parse(Some(&map([("recipe", strings(&["Button"]))])), true).unwrap();

    assert_eq!(
        dependencies,
        [Dependency::Recipe(RecipeDependency::new("Button"))]
    );
}

#[test]
fn testParseRecipeWhenNotAllowedThrows() {
    assert_error(
        DependencyParser::parse(Some(&map([("recipe", strings(&["Button"]))])), false),
        INVALID_ARGUMENT,
        "The dependency types \"recipe\" are not supported.",
    );
}

#[test]
fn testParseRejectsNonObject() {
    assert_error(
        DependencyParser::parse(Some(&PhpArray::list([php_value::Value::from("foo")])), true),
        INVALID_ARGUMENT,
        "The \"dependencies\" property must be an object.",
    );
}

#[test]
fn testParseRejectsUnsupportedType() {
    assert_error(
        DependencyParser::parse(Some(&map([("unknown", strings(&["foo"]))])), true),
        INVALID_ARGUMENT,
        "The dependency types \"unknown\" are not supported.",
    );
}
