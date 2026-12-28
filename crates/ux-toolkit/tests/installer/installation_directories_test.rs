//! Upstream: symfony/ux-toolkit tests/Installer/InstallationDirectoriesTest.php

use rstest::rstest;
use symfony_ux_toolkit::installer::InstallationDirectories;

use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testResolvesPlaceholdersToTheDefaultDirectories() {
    let directories = InstallationDirectories::default();

    for (path, expected) in [
        (
            "%COMPONENTS_DIR%/Dialog.html.twig",
            "templates/components/Dialog.html.twig",
        ),
        (
            "%CONTROLLERS_DIR%/dialog_controller.js",
            "assets/controllers/dialog_controller.js",
        ),
        ("assets/styles/kit.css", "assets/styles/kit.css"),
    ] {
        assert_eq!(directories.resolve(path).unwrap(), expected);
    }
    assert_eq!(directories.get_component_name_prefix(), "");
    assert_eq!(directories.get_stimulus_identifier_prefix(), "");
}

#[test]
fn testResolvesPlaceholdersToTheConfiguredDirectories() {
    let directories =
        InstallationDirectories::new("templates/ui/", None, "assets/js/controllers", None).unwrap();

    assert_eq!(
        directories
            .resolve("%COMPONENTS_DIR%/Button.html.twig")
            .unwrap(),
        "templates/ui/Button.html.twig"
    );
    assert_eq!(
        directories
            .resolve("%CONTROLLERS_DIR%/dialog_controller.js")
            .unwrap(),
        "assets/js/controllers/dialog_controller.js"
    );
    assert_eq!(directories.get_component_name_prefix(), "");
    assert_eq!(directories.get_stimulus_identifier_prefix(), "");
}

#[test]
fn testResolvesPlaceholdersToTheConfiguredSubdirectories() {
    let directories = InstallationDirectories::new(
        "templates/components",
        Some("ui"),
        "assets/js/controllers",
        Some("ui"),
    )
    .unwrap();

    assert_eq!(
        directories
            .resolve("%COMPONENTS_DIR%/Button.html.twig")
            .unwrap(),
        "templates/components/ui/Button.html.twig"
    );
    assert_eq!(
        directories
            .resolve("%CONTROLLERS_DIR%/dialog_controller.js")
            .unwrap(),
        "assets/js/controllers/ui/dialog_controller.js"
    );
}

#[test]
fn testRejectsAnUnknownPlaceholder() {
    assert_error(
        InstallationDirectories::default().resolve("%TEMPLATES_DIR%/Button.html.twig"),
        INVALID_ARGUMENT,
        "Unknown placeholder \"%TEMPLATES_DIR%\" in \"%TEMPLATES_DIR%/Button.html.twig\"",
    );
}

#[rstest]
#[case::subdirectory("ui", "ui:", "ui--")]
#[case::nested_subdirectory("ui/forms/", "ui:forms:", "ui--forms--")]
#[case::subdirectory_with_an_underscore("my_ui", "my_ui:", "my-ui--")]
fn testDerivesPrefixesFromSubdirectories(
    #[case] subdirectory: &str,
    #[case] component_prefix: &str,
    #[case] controller_prefix: &str,
) {
    let directories = InstallationDirectories::new(
        "templates/components",
        Some(subdirectory),
        "assets/controllers",
        Some(subdirectory),
    )
    .unwrap();

    assert_eq!(directories.get_component_name_prefix(), component_prefix);
    assert_eq!(
        directories.get_stimulus_identifier_prefix(),
        controller_prefix
    );
}

#[test]
fn testRejectsAnEmptyDirectory() {
    assert_error(
        InstallationDirectories::normalize_directory(""),
        INVALID_ARGUMENT,
        "The directory must not be empty.",
    );
}

#[test]
fn testRejectsADirectoryWithANullByte() {
    assert_error(
        InstallationDirectories::normalize_directory("templates\0"),
        INVALID_ARGUMENT,
        "The directory must not contain a null byte.",
    );
}

#[rstest]
#[case("/var/www/templates")]
#[case("C:\\Windows")]
#[case("C:assets")]
#[case("\\\\server\\share")]
#[case("phar://assets")]
fn testRejectsAnAbsoluteDirectory(#[case] value: &str) {
    assert_error(
        InstallationDirectories::normalize_directory(value),
        INVALID_ARGUMENT,
        &format!("The directory \"{value}\" must be a relative path."),
    );
}

#[rstest]
#[case("../../../../etc")]
#[case("templates/../../../etc")]
#[case("..\\..\\etc")]
#[case("assets/..")]
fn testRejectsADirectoryEscapingTheProject(#[case] value: &str) {
    assert_error(
        InstallationDirectories::normalize_directory(value),
        INVALID_ARGUMENT,
        &format!("The path \"{value}\" must not escape its target directory."),
    );
}

#[test]
fn testRejectsTheProjectDirectory() {
    assert_error(
        InstallationDirectories::normalize_directory("."),
        INVALID_ARGUMENT,
        "The directory \".\" must be inside the project.",
    );
}

#[rstest]
#[case("")]
#[case(".")]
#[case("../../../../etc")]
#[case("ui\\..\\..\\etc")]
#[case("/ui")]
#[case("\\\\server\\share")]
#[case("php://filter/resource=ui")]
#[case("my ui")]
#[case("ui:forms")]
#[case("ui//forms")]
#[case("ui\0")]
fn testRejectsAnInvalidSubdirectory(#[case] value: &str) {
    assert_error(
        InstallationDirectories::normalize_subdirectory(value),
        INVALID_ARGUMENT,
        &format!(
            "The subdirectory \"{value}\" must only contain letters, digits, \"_\" and \"-\", with \"/\" between directories."
        ),
    );
}

#[rstest]
#[case::components_directory(("/components", None, "assets", None), "The directory \"/components\"")]
#[case::components_subdirectory(("templates", Some("../components"), "assets", None), "The subdirectory \"../components\"")]
#[case::controllers_directory(("templates", None, "/controllers", None), "The directory \"/controllers\"")]
#[case::controllers_subdirectory(("templates", None, "assets", Some("../controllers")), "The subdirectory \"../controllers\"")]
fn testValidatesEveryArgument(
    #[case] arguments: (&str, Option<&str>, &str, Option<&str>),
    #[case] expected_message: &str,
) {
    let (components_dir, components_subdirectory, controllers_dir, controllers_subdirectory) =
        arguments;
    assert_error(
        InstallationDirectories::new(
            components_dir,
            components_subdirectory,
            controllers_dir,
            controllers_subdirectory,
        ),
        INVALID_ARGUMENT,
        expected_message,
    );
}
