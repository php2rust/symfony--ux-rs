//! tests/Integration/Command/LockIconsCommandTest.php: `ux:icons:lock` on
//! a booted `TestKernel`, against the live api.iconify.design (each test
//! is skipped without it).
//!
//! `testIgnoresTheFinderNamesThatAreNotIconNames` is of
//! tests/Unit/Command/LockIconsCommandTest.php.
//!
//! Upstream: symfony/ux-icons tests/Integration/Command/LockIconsCommandTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the command shares its icon registry (Arc)"
)]

use std::fs;
use std::path::Path;
use std::sync::Arc;

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_cache::NullAdapter;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_client::{MockHttpClient, ResponseFactory};
use symfony_ux_icons::command::lock_icons_command::LockIconsCommand;
use symfony_ux_icons::icon_factory::IconFactory;
use symfony_ux_icons::iconify::Iconify;
use symfony_ux_icons::registry::local_svg_icon_registry::LocalSvgIconRegistry;
use tempfile::TempDir;

use crate::console::{execute_console_command, icon_dir_lock, iconify_online};
use crate::iconify_test::returned;
use crate::test_kernel::PHP_PROJECT_DIR;
use crate::util::InMemoryIconFinder;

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

#[rstest]
fn testIgnoresTheFinderNamesThatAreNotIconNames() {
    let dir = TempDir::with_prefix("ux_icons_lock_").unwrap();
    let icons = dir.path().join("assets/icons");
    fs::create_dir_all(&icons).unwrap();
    let client = MockHttpClient::with_factory(ResponseFactory::callback(|_, url, _| {
        if url.ends_with(b"/collections") {
            let tabler = php_array![
                "name" => "Tabler",
                "license" => php_array!["title" => "MIT"],
                "height" => 24,
            ];
            return Ok(returned(php_array!["tabler" => tabler]));
        }

        let icons = php_array![
            "home" => php_array!["body" => "<path d=\"M5 12H3\"/>"],
            "../../../templates/logo" => php_array!["body" => "<path d=\"M0 0\"/>"],
        ];
        Ok(returned(php_array!["icons" => icons]))
    }));
    let iconify = Iconify::new(
        NullAdapter::new(),
        IconFactory::new(),
        "https://example.com",
        Some(client),
        None,
    );
    let command = LockIconsCommand::command(
        Box::new(iconify),
        Arc::new(LocalSvgIconRegistry::new(
            IconFactory::new(),
            icons.to_string_lossy(),
            Vec::new(),
        )),
        Box::new(InMemoryIconFinder::new(&[
            "tabler:home",
            "tabler:../../../templates/logo",
        ])),
        PhpArray::new(),
        PhpArray::new(),
    )
    .unwrap();

    CommandTester::new(command)
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert!(icons.join("tabler/home.svg").exists());
    assert!(!dir.path().join("templates/logo.svg").exists());
}
