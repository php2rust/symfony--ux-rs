//! Upstream: symfony/ux-toolkit tests/Recipe/RecipeManifestTest.php

use symfony_ux_toolkit::dependency::{
    ConstraintVersion, Dependency, ImportmapPackageDependency, NpmPackageDependency,
    PhpPackageDependency, RecipeDependency,
};
use symfony_ux_toolkit::recipe::{RecipeManifest, RecipeType};

use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testFromJsonWithInvalidJson() {
    assert_error(
        RecipeManifest::from_json("test"),
        "JsonException",
        "Syntax error",
    );
}

#[track_caller]
fn invalid(json: &str, message: &str) {
    assert_error(RecipeManifest::from_json(json), INVALID_ARGUMENT, message);
}

#[test]
fn testFromJsonWithEmpty() {
    invalid("{}", "Property \"type\" is required.");
}

#[test]
fn testFromJsonWithInvalidType() {
    invalid(
        "    {\n        \"type\": \"test\"\n    }",
        "The recipe type \"test\" is not supported, valid types are \"block\", \"component\".",
    );
}

#[test]
fn testFromJsonWithMissingName() {
    invalid(
        "    {\n        \"type\": \"component\"\n    }",
        "Property \"name\" is required.",
    );
}

fn with_dependencies(dependencies: &str) -> String {
    format!(
        r#"{{
    "type": "component",
    "name": "MyComponent",
    "copy-files": {{
        "templates/": "templates/"
    }},
    "dependencies": {dependencies}
}}"#
    )
}

#[test]
fn testFromJsonWithInvalidDependencies() {
    invalid(
        &with_dependencies(r#"["foo"]"#),
        "The \"dependencies\" property must be an object.",
    );
}

#[test]
fn testFromJsonWithInvalidPhpDependency() {
    invalid(
        &with_dependencies(r#"{"composer": [""]}"#),
        "The dependency #0 of type \"composer\" must be a non-empty string.",
    );
}

#[test]
fn testFromJsonWithInvalidNpmDependency() {
    invalid(
        &with_dependencies(r#"{"composer": ["symfony/string"], "npm": [""]}"#),
        "The dependency #0 of type \"npm\" must be a non-empty string.",
    );
}

#[test]
fn testFromJsonWithInvalidImportmapDependency() {
    invalid(
        &with_dependencies(
            r#"{"composer": ["symfony/string"], "npm": ["tailwindcss"], "importmap": [""]}"#,
        ),
        "The dependency #0 of type \"importmap\" must be a non-empty string.",
    );
}

#[test]
fn testFromJsonWithInvalidRecipeDependency() {
    invalid(
        &with_dependencies(
            r#"{"composer": ["symfony/string"], "npm": ["tailwindcss"], "importmap": ["tailwindcss"], "recipe": [""]}"#,
        ),
        "The dependency #0 of type \"recipe\" must be a non-empty string.",
    );
}

#[test]
fn testFromJsonWithInvalidVersionAdded() {
    invalid(
        r#"{
    "type": "component",
    "name": "MyComponent",
    "version-added": "",
    "copy-files": {
        "templates/": "templates/"
    }
}"#,
        "The \"version-added\" property must be a non-empty string.",
    );
}

fn with_copy_files(source: &str, destination: &str) -> String {
    format!(
        r#"{{
    "type": "component",
    "name": "MyComponent",
    "copy-files": {{
        "{source}": "{destination}"
    }}
}}"#
    )
}

#[test]
fn testFromJsonWithTraversalInCopyFilesSource() {
    invalid(
        &with_copy_files("../../../../tmp/PWNED", "templates/"),
        "The path \"../../../../tmp/PWNED\" must not escape its target directory.",
    );
}

#[test]
fn testFromJsonWithTraversalInCopyFilesDestination() {
    invalid(
        &with_copy_files("templates/", "../../../../tmp/PWNED"),
        "The path \"../../../../tmp/PWNED\" must not escape its target directory.",
    );
}

#[test]
fn testFromJsonWithBackslashTraversalInCopyFilesDestination() {
    invalid(
        &with_copy_files("templates/", r"..\\..\\tmp\\PWNED"),
        r#"The path "..\..\tmp\PWNED" must not escape its target directory."#,
    );
}

#[test]
fn testFromJsonWithMinimumValidData() {
    let manifest = RecipeManifest::from_json(&with_copy_files("templates/", "templates/")).unwrap();

    assert_eq!(manifest.r#type, RecipeType::Component);
    assert_eq!(manifest.name, "MyComponent");
    assert_eq!(
        manifest.copy_files,
        [("templates/".to_owned(), "templates/".to_owned())]
    );
    assert_eq!(manifest.dependencies, []);
    assert_eq!(manifest.version_added, None);
}

#[test]
fn testFromJsonWithValidData() {
    let manifest = RecipeManifest::from_json(
        r#"{
    "type": "component",
    "name": "MyComponent",
    "version-added": "2.35",
    "copy-files": {
        "templates/": "templates/"
    },
    "dependencies": {
        "composer": [
            "tales-from-a-dev/twig-tailwind-extra:^1.0.0",
            "symfony/ux-twig-component:^2.29"
        ],
        "npm": [
            "tailwindcss@^4.0.0",
            "@tailwindplus/elements",
            "@tailwindplus/elements@1"
        ],
        "importmap": [
            "@hotwired/stimulus"
        ],
        "recipe": [
            "OtherComponent"
        ]
    }
}"#,
    )
    .unwrap();

    assert_eq!(manifest.r#type, RecipeType::Component);
    assert_eq!(manifest.name, "MyComponent");
    assert_eq!(manifest.version_added.as_deref(), Some("2.35"));
    assert_eq!(
        manifest.copy_files,
        [("templates/".to_owned(), "templates/".to_owned())]
    );
    let php = |name: &str, version: &str| {
        Dependency::PhpPackage(
            PhpPackageDependency::new(name, Some(ConstraintVersion::new(version))).unwrap(),
        )
    };
    assert_eq!(
        manifest.dependencies,
        [
            Dependency::Recipe(RecipeDependency::new("OtherComponent")),
            php("tales-from-a-dev/twig-tailwind-extra", "^1.0.0"),
            php("symfony/ux-twig-component", "^2.29"),
            Dependency::NpmPackage(
                NpmPackageDependency::new("tailwindcss", Some(ConstraintVersion::new("^4.0.0")))
                    .unwrap()
            ),
            Dependency::NpmPackage(
                NpmPackageDependency::new("@tailwindplus/elements", None).unwrap()
            ),
            Dependency::NpmPackage(
                NpmPackageDependency::new(
                    "@tailwindplus/elements",
                    Some(ConstraintVersion::new("1"))
                )
                .unwrap()
            ),
            Dependency::ImportmapPackage(ImportmapPackageDependency::new("@hotwired/stimulus")),
        ]
    );
}
