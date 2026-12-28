//! tests/Integration/Command/ImportIconCommandTest.php: `ux:icons:import`
//! on a booted `TestKernel`, against the live api.iconify.design (each
//! test is skipped without it).
//!
//! Upstream: symfony/ux-icons tests/Integration/Command/ImportIconCommandTest.php

use std::fs;
use std::path::Path;

use crate::console::{execute_console_command, icon_dir_lock, iconify_online};
use crate::test_kernel::PHP_PROJECT_DIR;

const CLASS: &str = "Symfony\\UX\\Icons\\Tests\\Integration\\Command\\ImportIconCommandTest";

const ICONS: [&str; 2] = ["uiw/dashboard.svg", "lucide/circle.svg"];

/// `self::ICON_DIR`: the kernel's icon directory.
fn icon_dir() -> String {
    format!("{PHP_PROJECT_DIR}/tests/Fixtures/icons")
}

/// `#[Before] #[After] cleanup()`.
struct Cleanup;

impl Cleanup {
    fn new() -> Self {
        cleanup();
        Self
    }
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        cleanup();
    }
}

fn cleanup() {
    for icon in ICONS {
        let _ = fs::remove_file(format!("{}/{icon}", icon_dir()));
    }
}

#[test]
fn testCanImportIcon() {
    if !iconify_online() {
        return;
    }
    let _icon_dir = icon_dir_lock();
    let _cleanup = Cleanup::new();
    let expected_file = format!("{}/uiw/dashboard.svg", icon_dir());
    assert!(!Path::new(&expected_file).exists());

    let (status, output) = execute_console_command(CLASS, "ux:icons:import uiw:dashboard");
    assert_eq!(0, status, "{output}");
    assert!(
        output.contains("Icon set: uiw icons (License: MIT)"),
        "{output}"
    );
    assert!(output.contains("Importing uiw:dashboard"), "{output}");

    assert!(Path::new(&expected_file).exists());
}

#[test]
fn testImportInvalidIconName() {
    if !iconify_online() {
        return;
    }
    let _icon_dir = icon_dir_lock();
    let _cleanup = Cleanup::new();
    let (status, output) = execute_console_command(CLASS, "ux:icons:import something");
    assert_eq!(1, status, "{output}");
    assert!(
        output.contains("[ERROR] Invalid icon name \"something\"."),
        "{output}"
    );
}

#[test]
fn testImportIconNameWithTrailingNewline() {
    let _icon_dir = icon_dir_lock();
    let _cleanup = Cleanup::new();
    let (status, output) = execute_console_command(CLASS, "ux:icons:import \"lucide:circle\n\"");
    assert_eq!(1, status, "{output}");
    assert!(
        output.contains("[ERROR] Invalid icon name \"lucide:circle"),
        "{output}"
    );
}

#[test]
fn testImportNonExistentIconSet() {
    if !iconify_online() {
        return;
    }
    let _icon_dir = icon_dir_lock();
    let _cleanup = Cleanup::new();
    let (status, output) = execute_console_command(CLASS, "ux:icons:import something:invalid");
    assert_eq!(1, status, "{output}");
    assert!(
        output.contains("[ERROR] Icon set \"something\" not found."),
        "{output}"
    );
}

#[test]
fn testImportNonExistentIcon() {
    if !iconify_online() {
        return;
    }
    let _icon_dir = icon_dir_lock();
    let _cleanup = Cleanup::new();
    let (status, output) =
        execute_console_command(CLASS, "ux:icons:import lucide:not-existing-icon");
    assert_eq!(1, status, "{output}");
    assert!(
        output.contains("Not Found lucide:not-existing-icon"),
        "{output}"
    );
    assert!(output.contains("[ERROR] Imported 0/1 icons."), "{output}");

    assert!(!Path::new(&format!("{}/not-existing-icon.svg", icon_dir())).exists());
}

#[test]
fn testImportNonExistentIconWithExistentOne() {
    if !iconify_online() {
        return;
    }
    let _icon_dir = icon_dir_lock();
    let _cleanup = Cleanup::new();
    let (status, output) = execute_console_command(
        CLASS,
        "ux:icons:import lucide:circle lucide:not-existing-icon",
    );
    assert_eq!(0, status, "{output}");
    assert!(output.contains("Imported lucide:circle"), "{output}");
    assert!(
        output.contains("Not Found lucide:not-existing-icon"),
        "{output}"
    );
    assert!(output.contains("[WARNING] Imported 1/2 icons."), "{output}");

    assert!(!Path::new(&format!("{}/not-existing-icon.svg", icon_dir())).exists());
}
