//! Upstream: symfony/ux-toolkit tests/Registry/LocalRegistryTest.php

use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::kit::{KitFactory, KitSynchronizer};
use symfony_ux_toolkit::recipe::RecipeSynchronizer;
use symfony_ux_toolkit::registry::{LocalRegistry, RegistryInterface};

/// The services `ux_toolkit.kit.kit_factory` and `filesystem`.
fn local_registry() -> LocalRegistry {
    LocalRegistry::new(
        KitFactory::new(
            Filesystem::new(),
            KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
        ),
        Filesystem::new(),
    )
}

#[test]
fn testCanGetKit() {
    let kit = local_registry().get_kit("shadcn").unwrap();

    assert_eq!(kit.manifest.name, "Shadcn UI");
}

#[test]
fn testExists() {
    assert!(LocalRegistry::exists("shadcn"));
    assert!(!LocalRegistry::exists("does-not-exist"));
    // A traversal attempt is rejected by the name guard, never hitting the filesystem.
    assert!(!LocalRegistry::exists("../../etc"));
}

#[test]
fn testGetAvailableKits() {
    let kits = local_registry().get_available_kits().unwrap();

    let names: Vec<String> = kits.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(LocalRegistry::get_available_kits_name().unwrap(), names);
    let shadcn = kits.iter().find(|(name, _)| name == "shadcn").unwrap();
    assert_eq!(shadcn.1.manifest.name, "Shadcn UI");
}
