//! tests/Integration/Command/LockIconsCommandTest.php: `ux:icons:lock` on
//! a booted `TestKernel`, against the live api.iconify.design (each test
//! is skipped without it).
//!
//! Upstream: symfony/ux-icons tests/Integration/Command/LockIconsCommandTest.php

use std::fs;
use std::path::Path;

use crate::console::{execute_console_command, icon_dir_lock, iconify_online};
use crate::test_kernel::PHP_PROJECT_DIR;

const CLASS: &str = "Symfony\\UX\\Icons\\Tests\\Integration\\Command\\LockIconsCommandTest";

/// `self::ICONS`, under the kernel's icon directory.
fn icons() -> Vec<String> {
    [
        "iconamoon/3d-duotone.svg",
        "flag/eu-4x3.svg",
        "lucide/circle.svg",
        "lucide/circle-off.svg",
        "lucide/mail.svg",
    ]
    .iter()
    .map(|icon| format!("{PHP_PROJECT_DIR}/tests/Fixtures/icons/{icon}"))
    .collect()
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
    for icon in icons() {
        let _ = fs::remove_file(icon);
    }
}

#[test]
fn testImportFoundIcons() {
    if !iconify_online() {
        return;
    }
    let _icon_dir = icon_dir_lock();
    let _cleanup = Cleanup::new();
    for icon in icons() {
        assert!(!Path::new(&icon).exists(), "{icon}");
    }

    assert_all_icons_imported(&execute_console_command(CLASS, "ux:icons:lock"));

    for icon in icons() {
        assert!(Path::new(&icon).exists(), "{icon}");
    }

    let (status, output) = execute_console_command(CLASS, "ux:icons:lock");
    assert_eq!(0, status, "{output}");
    assert!(output.contains("Imported 0 icons"), "{output}");
}

#[test]
fn testForceImportFoundIcons() {
    if !iconify_online() {
        return;
    }
    let _icon_dir = icon_dir_lock();
    let _cleanup = Cleanup::new();
    assert_all_icons_imported(&execute_console_command(CLASS, "ux:icons:lock"));
    assert_all_icons_imported(&execute_console_command(CLASS, "ux:icons:lock --force"));
}

fn assert_all_icons_imported((status, output): &(i64, String)) {
    assert_eq!(0, *status, "{output}");
    for expected in [
        "Scanning project for icons...",
        "Imported lucide:circle",
        "Imported lucide:circle-off",
        "Imported flag:eu-4x3",
        "Imported iconamoon:3d-duotone",
        // provided by InMemoryIconFinder, not found in any template
        "Imported lucide:mail",
        "Imported 5 icons",
    ] {
        assert!(output.contains(expected), "{expected}: {output}");
    }
}
