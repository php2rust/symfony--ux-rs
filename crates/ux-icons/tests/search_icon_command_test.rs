//! tests/Integration/Command/SearchIconCommandTest.php: `ux:icons:search`
//! on a booted `TestKernel`, against the live api.iconify.design (each
//! test is skipped without it).
//!
//! Upstream: symfony/ux-icons tests/Integration/Command/SearchIconCommandTest.php

use crate::console::{execute_console_command, iconify_online};

const CLASS: &str = "Symfony\\UX\\Icons\\Tests\\Integration\\Command\\SearchIconCommandTest";

/// `$this->consoleCommand($command)->execute()->assertSuccessful()`,
/// then each `assertOutputContains()`.
fn assert_search(command: &str, expected: &[&str]) {
    let (status, output) = execute_console_command(CLASS, command);
    assert_eq!(0, status, "{output}");
    for expected in expected {
        assert!(output.contains(expected), "{expected}: {output}");
    }
}

#[test]
fn testSearchWithPrefix() {
    if !iconify_online() {
        return;
    }
    assert_search(
        "ux:icons:search iconoir",
        &[
            "Icon set",
            "Iconoir",
            "Icons",
            "License",
            "MIT",
            "Prefix",
            "iconoir",
            "Example",
            "iconoir:",
            "php bin/console ux:icons:search iconoir",
        ],
    );
}

#[test]
fn testSearchWithPrefixMatchingMultipleSet() {
    if !iconify_online() {
        return;
    }
    assert_search(
        "ux:icons:search box",
        &[
            "Boxicons",
            "boxicons ",
            "BoxIcons v2 Solid",
            "bxs ",
            "Boxicons Brands",
            "bxl ",
        ],
    );
}

#[test]
fn testSearchWithPrefixName() {
    if !iconify_online() {
        return;
    }
    assert_search(
        "ux:icons:search lucide arrow",
        &[
            "Searching Lucide icons \"arrow\"...",
            "lucide:arrow-",
            "lucide:circle-arrow",
            "See all the lucide icons",
            "https://ux.symfony.com/icons?set=lucide",
        ],
    );
}
