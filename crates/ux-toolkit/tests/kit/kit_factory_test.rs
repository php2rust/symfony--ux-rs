//! Upstream: symfony/ux-toolkit tests/Kit/KitFactoryTest.php

use std::path::Path;

use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::kit::{KitFactory, KitSynchronizer};
use symfony_ux_toolkit::recipe::{Recipe, RecipeSynchronizer};

use crate::support::{INVALID_ARGUMENT, assert_error, fixture_kit_path, kits_dir};

/// The services `filesystem` and `ux_toolkit.kit.kit_synchronizer` of the
/// test kernel.
fn create_kit_factory() -> KitFactory {
    KitFactory::new(
        Filesystem::new(),
        KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
    )
}

#[test]
fn testShouldFailIfPathIsNotAbsolute() {
    assert_error(
        create_kit_factory().create_kit_from_absolute_path("shadcn"),
        INVALID_ARGUMENT,
        "Path \"shadcn\" is not absolute.",
    );
}

#[test]
fn testShouldFailIfKitDoesNotExist() {
    let path = format!("{}/does-not-exist", kits_dir());
    assert_error(
        create_kit_factory().create_kit_from_absolute_path(&path),
        INVALID_ARGUMENT,
        &format!("Path \"{path}\" does not exist."),
    );
}

#[test]
fn testCanCreateShadcnKit() {
    let kit = create_kit_factory()
        .create_kit_from_absolute_path(&format!("{}/shadcn", kits_dir()))
        .unwrap();

    assert_ne!(kit.get_recipes(None), Vec::<&Recipe>::new());

    for recipe in kit.get_recipes(None) {
        assert_ne!(recipe.absolute_path, "");
        assert_ne!(recipe.manifest.name, "");
        assert_ne!(recipe.get_files().unwrap(), &[]);
    }
}

#[test]
fn testShouldRejectKitWithRecipeEscapingItsDirectory() {
    // A malicious recipe whose "copy-files" tries to write outside the recipe directory
    // must be rejected when the kit (and its recipes) are loaded, before any file is touched.
    let pwned_path = Path::new("/tmp/PWNED");
    let already_existed = pwned_path.exists();

    let result = create_kit_factory().create_kit_from_absolute_path(&fixture_kit_path("malicious"));
    let error = result.expect_err("a RuntimeException");
    assert!(error.is_a("RuntimeException"), "{error}");
    assert!(
        error
            .message()
            .contains("must not escape its target directory."),
        "{error}"
    );
    assert_eq!(
        already_existed,
        pwned_path.exists(),
        "No file should have been written outside the recipe directory."
    );
}
