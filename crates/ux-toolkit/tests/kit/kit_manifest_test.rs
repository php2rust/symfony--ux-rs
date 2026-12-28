//! Upstream: symfony/ux-toolkit tests/Kit/KitManifestTest.php

use std::fs;
use std::path::PathBuf;

use rstest::rstest;
use symfony_ux_toolkit::dependency::Dependency;
use symfony_ux_toolkit::kit::KitManifest;

use crate::support::{INVALID_ARGUMENT, assert_error};

#[track_caller]
fn invalid(json: &str, message: &str) {
    assert_error(KitManifest::from_json(json), INVALID_ARGUMENT, message);
}

#[test]
fn testFromJsonWithInvalidJson() {
    assert_error(
        KitManifest::from_json("test"),
        "JsonException",
        "Syntax error",
    );
}

#[test]
fn testFromJsonWithEmpty() {
    invalid("{}", "Property \"name\" is required.");
}

#[test]
fn testFromJsonWithMissingDescription() {
    invalid(
        r#"{"name": "kit"}"#,
        "Property \"description\" is required.",
    );
}

#[test]
fn testFromJsonWithMissingLicense() {
    invalid(
        r#"{"name": "kit", "description": "A kit"}"#,
        "Property \"license\" is required.",
    );
}

#[test]
fn testFromJsonWithMissingHomepage() {
    invalid(
        r#"{"name": "kit", "description": "A kit", "license": "MIT"}"#,
        "Property \"homepage\" is required.",
    );
}

#[test]
fn testFromJsonWithInvalidHomepage() {
    invalid(
        r#"{"name": "kit", "description": "A kit", "license": "MIT", "homepage": "not-a-url"}"#,
        "Invalid homepage URL \"not-a-url\".",
    );
}

#[test]
fn testFromJsonWithValidData() {
    let manifest = KitManifest::from_json(
        r#"{
    "name": "kit",
    "description": "A kit",
    "license": "MIT",
    "homepage": "https://example.com"
}"#,
    )
    .unwrap();

    assert_eq!(manifest.name, "kit");
    assert_eq!(manifest.description, "A kit");
    assert_eq!(manifest.license, "MIT");
    assert_eq!(manifest.homepage, "https://example.com");
    assert_eq!(manifest.dependencies, []);
    assert_eq!(manifest.color, None);
    assert_eq!(manifest.icon, None);
}

#[test]
fn testFromJsonWithColorAndIcon() {
    let manifest = KitManifest::from_json(
        r##"{
    "name": "kit",
    "description": "A kit",
    "license": "MIT",
    "homepage": "https://example.com",
    "color": "#000000",
    "icon": "icon.svg"
}"##,
    )
    .unwrap();

    assert_eq!(manifest.color.as_deref(), Some("#000000"));
    assert_eq!(manifest.icon.as_deref(), Some("icon.svg"));
}

#[test]
fn testFromJsonWithDependencies() {
    let manifest = KitManifest::from_json(
        r#"{
    "name": "kit",
    "description": "A kit",
    "license": "MIT",
    "homepage": "https://example.com",
    "dependencies": {
        "composer": ["twig/extra-bundle"],
        "npm": ["flowbite"],
        "importmap": ["flowbite"]
    }
}"#,
    )
    .unwrap();

    assert_eq!(manifest.dependencies.len(), 3);
    assert!(matches!(
        manifest.dependencies[0],
        Dependency::PhpPackage(_)
    ));
    assert!(matches!(
        manifest.dependencies[1],
        Dependency::NpmPackage(_)
    ));
    assert!(matches!(
        manifest.dependencies[2],
        Dependency::ImportmapPackage(_)
    ));
}

#[test]
fn testFromJsonRejectsRecipeDependency() {
    invalid(
        r#"{
    "name": "kit",
    "description": "A kit",
    "license": "MIT",
    "homepage": "https://example.com",
    "dependencies": {
        "recipe": ["Button"]
    }
}"#,
        "The dependency types \"recipe\" are not supported.",
    );
}

/// The manifest of a kit with one `copy-files` entry.
fn with_copy_files(source: &str, destination: &str) -> String {
    format!(
        r#"{{
    "name": "kit",
    "description": "A kit",
    "license": "MIT",
    "homepage": "https://example.com",
    "copy-files": {{
        "{source}": "{destination}"
    }}
}}"#
    )
}

#[test]
fn testFromJsonWithCopyFiles() {
    let manifest =
        KitManifest::from_json(&with_copy_files("assets/fonts/", "assets/fonts/")).unwrap();

    assert_eq!(
        manifest.copy_files,
        [("assets/fonts/".to_owned(), "assets/fonts/".to_owned())]
    );
}

#[rstest]
#[case(
    "/etc/fonts/",
    "assets/fonts/",
    "Copy file source \"/etc/fonts/\" must be a relative path."
)]
#[case(
    "assets/fonts/",
    "/var/www/",
    "Copy file destination \"/var/www/\" must be a relative path."
)]
#[case(
    "../fonts/",
    "assets/fonts/",
    "The path \"../fonts/\" must not escape its target directory."
)]
#[case(
    "assets/fonts/",
    "assets/../../fonts/",
    "The path \"assets/../../fonts/\" must not escape its target directory."
)]
#[case("vcs/", ".git/", "The path \".git/\" is reserved by Git.")]
#[case("assets/fonts/", "%FONTS_DIR%/", "Unknown placeholder \"%FONTS_DIR%\"")]
fn testFromJsonRejectsInvalidCopyFiles(
    #[case] source: &str,
    #[case] destination: &str,
    #[case] expected_message: &str,
) {
    invalid(&with_copy_files(source, destination), expected_message);
}

#[rstest]
fn testBundledKitHomepageIsItsPageOnUxSymfonyCom(
    #[files("kits/*")]
    #[dirs]
    kit_path: PathBuf,
) {
    let manifest = fs::read_to_string(kit_path.join("manifest.json")).unwrap();
    let manifest = KitManifest::from_json(&manifest).unwrap();

    let kit_name = kit_path.file_name().unwrap().to_str().unwrap();
    assert_eq!(
        manifest.homepage,
        format!("https://ux.symfony.com/toolkit/kits/{kit_name}")
    );
}
