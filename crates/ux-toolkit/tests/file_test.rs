//! Upstream: symfony/ux-toolkit tests/FileTest.php

use symfony_ux_toolkit::File;

use crate::support::{INVALID_ARGUMENT, assert_error};

/// `__FILE__`: an absolute path.
const FILE: &str = "/app/tests/FileTest.php";

#[test]
fn testShouldFailIfSourcePathIsNotRelative() {
    assert_error(
        File::new(
            format!("{FILE}/templates/components/Button.html.twig"),
            format!("{FILE}Button.html.twig"),
        ),
        INVALID_ARGUMENT,
        &format!(
            "The source path \"{FILE}/templates/components/Button.html.twig\" must be relative."
        ),
    );
}

#[test]
fn testShouldFailIfDestinationPathIsNotRelative() {
    assert_error(
        File::new(
            "templates/components/Button.html.twig",
            format!("{FILE}Button.html.twig"),
        ),
        INVALID_ARGUMENT,
        &format!("The destination path \"{FILE}Button.html.twig\" must be relative."),
    );
}

#[test]
fn testShouldFailIfSourcePathEscapesTargetDirectory() {
    assert_error(
        File::new(
            "../../../../tmp/PWNED.html.twig",
            "templates/components/Button.html.twig",
        ),
        INVALID_ARGUMENT,
        "The path \"../../../../tmp/PWNED.html.twig\" must not escape its target directory.",
    );
}

#[test]
fn testShouldFailIfDestinationPathEscapesTargetDirectory() {
    assert_error(
        File::new(
            "templates/components/Button.html.twig",
            "../../../../tmp/PWNED.html.twig",
        ),
        INVALID_ARGUMENT,
        "The path \"../../../../tmp/PWNED.html.twig\" must not escape its target directory.",
    );
}

#[test]
fn testCanInstantiateFile() {
    let file = File::new(
        "src-templates/components/Button.html.twig",
        "dist-templates/components/Button.html.twig",
    )
    .unwrap();

    assert_eq!(
        file.source_relative_path_name,
        "src-templates/components/Button.html.twig"
    );
    assert_eq!(
        file.destination_relative_path_name,
        "dist-templates/components/Button.html.twig"
    );
    assert_eq!(
        file.to_string(),
        "src-templates/components/Button.html.twig"
    );
}

#[test]
fn testCanInstantiateFileWithSubComponent() {
    let file = File::new(
        "src-templates/components/Table/Body.html.twig",
        "dest-templates/components/Table/Body.html.twig",
    )
    .unwrap();

    assert_eq!(
        file.source_relative_path_name,
        "src-templates/components/Table/Body.html.twig"
    );
    assert_eq!(
        file.destination_relative_path_name,
        "dest-templates/components/Table/Body.html.twig"
    );
    assert_eq!(
        file.to_string(),
        "src-templates/components/Table/Body.html.twig"
    );
}

#[test]
fn testShouldFailIfDestinationPathIsReservedByGit() {
    assert_error(
        File::new("vcs/commondir", ".git/commondir"),
        INVALID_ARGUMENT,
        "The path \".git/commondir\" is reserved by Git.",
    );
}

#[test]
fn testShouldFailIfSourcePathContainsAControlCharacter() {
    assert_error(
        File::new(
            "templates/\x1b[2J/Button.html.twig",
            "templates/components/Button.html.twig",
        ),
        INVALID_ARGUMENT,
        "The path \"templates/\\x1B[2J/Button.html.twig\" must not contain control characters.",
    );
}

#[test]
fn testShouldFailIfDestinationPathContainsAControlCharacter() {
    assert_error(
        File::new(
            "templates/components/Button.html.twig",
            "templates/\u{202e}gnp.twig",
        ),
        INVALID_ARGUMENT,
        "The path \"templates/\\u{202E}gnp.twig\" must not contain control characters.",
    );
}
