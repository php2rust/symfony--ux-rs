//! Port of tests/UXPaginationBundleTest.php.
//!
//! The bundle's path is the package directory under `vendor://`, where
//! the bundle embeds `composer.json`.
//!
//! Upstream: symfony/ux-pagination tests/UXPaginationBundleTest.php

use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_finder::fs;
use symfony_ux_pagination::ux_pagination_bundle::{DIR, UxPaginationBundle};

#[test]
fn testGetContainerExtensionReturnsExtensionWithCorrectAlias() {
    let bundle = UxPaginationBundle::bundle();
    let extension = bundle.get_container_extension().unwrap();

    let extension = extension.expect("an extension");
    assert_eq!("ux_pagination", extension.get_alias());
}

#[test]
fn testGetPathReturnsParentDirectory() {
    let bundle = UxPaginationBundle::bundle();
    let path = bundle.get_path();

    assert_eq!(format!("vendor://{DIR}"), path);
    assert!(fs::is_dir(path.as_bytes()));
    assert!(fs::is_file(format!("{path}/composer.json").as_bytes()));
}
