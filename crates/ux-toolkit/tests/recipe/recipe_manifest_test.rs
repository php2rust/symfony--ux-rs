//! Upstream: symfony/ux-toolkit tests/Recipe/RecipeManifestTest.php

use rstest::rstest;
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
            PhpPackageDependency::new(name, Some(ConstraintVersion::new(version).unwrap()))
                .unwrap(),
        )
    };
    assert_eq!(
        manifest.dependencies,
        [
            Dependency::Recipe(RecipeDependency::new("OtherComponent")),
            php("tales-from-a-dev/twig-tailwind-extra", "^1.0.0"),
            php("symfony/ux-twig-component", "^2.29"),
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
            Dependency::NpmPackage(
                NpmPackageDependency::new(
                    "@tailwindplus/elements",
                    Some(ConstraintVersion::new("1").unwrap())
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
fn testFromJsonWithDestinationReservedByGitInCopyFiles() {
    invalid(
        &with_copy_files("vcs/", ".git/"),
        "The path \".git/\" is reserved by Git.",
    );
}

#[test]
fn testFromJsonWithTraversalAfterAPlaceholderInCopyFilesDestination() {
    invalid(
        &with_copy_files("templates/", "%COMPONENTS_DIR%/../../tmp/PWNED"),
        "The path \"%COMPONENTS_DIR%/../../tmp/PWNED\" must not escape its target directory.",
    );
}

#[test]
fn testFromJsonWithUnknownPlaceholderInCopyFilesDestination() {
    invalid(
        &with_copy_files("templates/", "%TEMPLATES_DIR%/"),
        "Unknown placeholder \"%TEMPLATES_DIR%\" in \"%TEMPLATES_DIR%/\"",
    );
}

#[test]
fn testFromJsonWithAControlCharacterInCopyFiles() {
    invalid(
        &with_copy_files("notes/", "notes/\\u001b[2J/"),
        "The path \"notes/\\x1B[2J/\" must not contain control characters.",
    );
}

#[test]
fn testFromJsonWithPlaceholdersInCopyFilesDestination() {
    let manifest = RecipeManifest::from_json(
        r#"{
    "type": "component",
    "name": "MyComponent",
    "copy-files": {
        "assets/controllers/": "%CONTROLLERS_DIR%/",
        "templates/components/": "%COMPONENTS_DIR%/"
    }
}"#,
    )
    .unwrap();

    assert_eq!(
        manifest.copy_files,
        [
            ("assets/controllers/", "%CONTROLLERS_DIR%/"),
            ("templates/components/", "%COMPONENTS_DIR%/"),
        ]
        .map(|(source, destination)| (source.to_owned(), destination.to_owned()))
    );
}

#[rstest]
#[case(".{.,x}/")]
#[case("templates/*")]
#[case("templates/?")]
#[case("templates/[a-z]")]
#[case("templates/{a,b}")]
#[case("templates/a]")]
#[case("templates/a}")]
fn testFromJsonWithGlobCharactersInCopyFilesSource(#[case] source: &str) {
    invalid(
        &with_copy_files(source, "templates/"),
        &format!("The path \"{source}\" must not contain glob characters."),
    );
}

/// A manifest with the JSON object `dependencies`.
fn with_json_dependencies(dependencies: &serde_json::Value) -> String {
    serde_json::json!({
        "type": "component",
        "name": "MyComponent",
        "description": "An incredible component",
        "copy-files": {"templates/": "templates/"},
        "dependencies": dependencies,
    })
    .to_string()
}

#[rstest]
#[case("composer", "a/b:^1 --no-plugins")]
#[case("composer", "a/b:^1 --no-plugins; id")]
#[case("composer", "a/b:1; id")]
#[case("composer", "a/b:1\r2")]
#[case("composer", "a/b:</><fg=black>1")]
#[case("composer", "a/b:")]
#[case("npm", "a@--ignore-scripts")]
#[case("npm", "--ignore-scripts")]
#[case("npm", "a@1; id")]
#[case("npm", "a@1\r2")]
#[case("npm", "a@</><fg=black>1")]
#[case("importmap", "a; id")]
#[case("importmap", "a --force")]
#[case("importmap", "<fg=black>a</>")]
#[case("importmap", "a\r")]
fn testFromJsonWithInvalidDependencyVersionOrName(#[case] r#type: &str, #[case] dependency: &str) {
    invalid(
        &with_json_dependencies(&serde_json::json!({r#type: [dependency]})),
        "nvalid ",
    );
}

#[rstest]
#[case("^1.0", "^5.0.0")]
#[case("~2.3.4", "~5.0")]
#[case(">=1.2 <2.0", ">=1.2 <2.0")]
#[case("^1.0 || ^2.0", "^1.0 || ^2.0")]
#[case("1.x", "1.x")]
#[case("dev-main", "latest")]
fn testFromJsonWithValidDependencyVersions(
    #[case] composer_version: &str,
    #[case] npm_version: &str,
) {
    let manifest = RecipeManifest::from_json(&with_json_dependencies(&serde_json::json!({
        "composer": [format!("a/b:{composer_version}")],
        "npm": [format!("c@{npm_version}")],
    })))
    .unwrap();

    let version = |version: &str| Some(ConstraintVersion::new(version).unwrap());
    assert_eq!(
        manifest.dependencies,
        [
            Dependency::PhpPackage(
                PhpPackageDependency::new("a/b", version(composer_version)).unwrap()
            ),
            Dependency::NpmPackage(NpmPackageDependency::new("c", version(npm_version)).unwrap()),
        ]
    );
}

#[test]
fn testFromJsonWithAControlCharacterInTheName() {
    invalid(
        r#"{
    "type": "component",
    "name": "Button\u001b[2J",
    "copy-files": {}
}"#,
        r#"Invalid recipe name "Button\x1B[2J"."#,
    );
}
