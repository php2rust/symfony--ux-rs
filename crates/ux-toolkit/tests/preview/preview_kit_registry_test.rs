//! Upstream: symfony/ux-toolkit tests/Preview/PreviewKitRegistryTest.php

use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::kit::{KitFactory, KitSynchronizer};
use symfony_ux_toolkit::preview::PreviewKitRegistry;
use symfony_ux_toolkit::recipe::RecipeSynchronizer;

use crate::support::fixture_kit_path;

fn create_registry(kit_dirs: &[(&str, &str)]) -> PreviewKitRegistry {
    PreviewKitRegistry::new(
        KitFactory::new(
            Filesystem::new(),
            KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
        ),
        kit_dirs
            .iter()
            .map(|(name, dir)| ((*name).to_owned(), (*dir).to_owned()))
            .collect(),
    )
}

#[test]
fn testLoadsOnlyTheRequestedKit() {
    let preview = fixture_kit_path("preview");
    let registry = create_registry(&[("preview", &preview), ("broken", "/does/not/exist")]);

    let kit = registry.get_kit("preview").unwrap().unwrap();

    assert_eq!(kit.absolute_path, preview);
}

#[test]
fn testReturnsNullForAKitThatIsNotPreviewed() {
    let preview = fixture_kit_path("preview");
    let registry = create_registry(&[("preview", &preview)]);

    assert!(registry.get_kit("shadcn").unwrap().is_none());
}

#[test]
fn testListsTheKitsByName() {
    let preview = fixture_kit_path("preview");
    let plain = fixture_kit_path("preview-plain");
    let registry = create_registry(&[("preview", &preview), ("plain", &plain)]);

    let names: Vec<&str> = registry
        .get_kits()
        .unwrap()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["preview", "plain"]);
}
