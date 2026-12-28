//! Upstream: symfony/ux-toolkit tests/Kit/KitSynchronizerTest.php

use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::dependency::{ConstraintVersion, Dependency, PhpPackageDependency};
use symfony_ux_toolkit::kit::KitSynchronizer;
use symfony_ux_toolkit::recipe::RecipeSynchronizer;

use crate::support::create_local_kit;

#[test]
fn testCanResolveDependencies() {
    let kit_synchronizer = KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer);
    let mut kit = create_local_kit("shadcn");

    kit_synchronizer.synchronize(&mut kit).unwrap();

    let php = |name: &str, version: Option<&str>| {
        Dependency::PhpPackage(
            PhpPackageDependency::new(
                name,
                version.map(|version| ConstraintVersion::new(version).unwrap()),
            )
            .unwrap(),
        )
    };
    assert_eq!(
        kit.get_recipe("button", None)
            .unwrap()
            .manifest
            .dependencies,
        [
            php("twig/extra-bundle", None),
            php("twig/html-extra", Some("^3.24.0")),
            php("symfony/ux-twig-component", Some("^3.5")),
            php("tales-from-a-dev/twig-tailwind-extra", Some("^1.3.0")),
        ]
    );
}
