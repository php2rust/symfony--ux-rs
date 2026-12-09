//! Port of tests/AssetMapper/AutoImportLocatorTest.php.
//!
//! Upstream: symfony/stimulus-bundle tests/AssetMapper/AutoImportLocatorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets and services as Arc"
)]

use std::path::PathBuf;
use std::sync::Arc;

use php_value::PhpArray;
use rstest::{fixture, rstest};
use symfony_asset_mapper::import_map::{ImportMapEntry, ImportMapType};
use symfony_stimulus_bundle::asset_mapper::auto_import_locator::{
    AutoImportLocator, LocateAutoImport,
};
use symfony_stimulus_bundle::ux::ux_package_metadata::UxPackageMetadata;

use crate::asset_mapper_doubles::{AssetMapperDouble, ImportMapConfigDouble, calls, mapped_asset};

/// `__DIR__.'/../fixtures'`.
#[fixture]
fn fixtures() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures").to_owned()
}

/// `new UxPackageMetadata($packageDirectory, [], $packageName)`.
fn metadata(package_directory: &str, package_name: &str) -> UxPackageMetadata {
    UxPackageMetadata {
        package_directory: PathBuf::from(package_directory),
        symfony_config: PhpArray::new(),
        package_name: package_name.to_owned(),
    }
}

#[rstest]
fn testLocateAutoImportCanHandleAssetMapperPath() {
    let asset_mapper = Arc::new(AssetMapperDouble::default().on_get_asset(|path| {
        assert_eq!(path, b"foo.css");
        Some(mapped_asset(b"foo.css", b"/path/to/foo.css", None))
    }));

    let locator = AutoImportLocator::new(
        Arc::new(ImportMapConfigDouble::default()),
        asset_mapper.clone(),
    );
    let package_metadata = metadata("foo", "bar");
    let auto_import = locator
        .locate_auto_import(b"foo.css", &package_metadata)
        .unwrap();
    assert_eq!(b"/path/to/foo.css".as_slice(), auto_import.path);
    assert!(!auto_import.is_bare_import);
    assert_eq!(1, calls(&asset_mapper.get_asset_calls));
}

#[rstest]
fn testLocateAutoImportHandlesFileInPackage(fixtures: String) {
    let package_metadata = metadata(
        &format!("{fixtures}/vendor/fake-vendor/ux-package1/assets"),
        "fake-vendor/ux-package1",
    );

    let expected = format!("{fixtures}/vendor/fake-vendor/ux-package1/assets/dist/styles.css");
    let asset_mapper = Arc::new(AssetMapperDouble::default().on_source_path(move |path| {
        assert_eq!(path, expected.as_bytes());
        Some(mapped_asset(b"styles.css", b"/path/to/styles.css", None))
    }));

    let locator = AutoImportLocator::new(
        Arc::new(ImportMapConfigDouble::default()),
        asset_mapper.clone(),
    );

    let auto_import = locator
        .locate_auto_import(
            b"@fake-vendor/ux-package1/dist/styles.css",
            &package_metadata,
        )
        .unwrap();
    assert_eq!(b"/path/to/styles.css".as_slice(), auto_import.path);
    assert!(!auto_import.is_bare_import);
    assert_eq!(1, calls(&asset_mapper.source_path_calls));
}

#[rstest]
fn testLocateAutoImportFromImportMap() {
    let import_map_config_reader =
        Arc::new(ImportMapConfigDouble::default().on_find_root(|name| {
            assert_eq!(name, b"tom-select/dist/css/tom-select.default.css");
            Some(ImportMapEntry::create_remote(
                "tom-select/dist/css/tom-select.default.css",
                ImportMapType::Css,
                "/path/to/vendor/tom-select.default.css",
                "1.0.0",
                "tom-select/dist/css/tom-select.default.css",
                false,
            ))
        }));

    let locator = AutoImportLocator::new(
        import_map_config_reader.clone(),
        Arc::new(AssetMapperDouble::default()),
    );

    let package_metadata = metadata("foo", "bar");
    let auto_import = locator
        .locate_auto_import(
            b"tom-select/dist/css/tom-select.default.css",
            &package_metadata,
        )
        .unwrap();
    assert_eq!(
        b"tom-select/dist/css/tom-select.default.css".as_slice(),
        auto_import.path
    );
    assert!(auto_import.is_bare_import);
    assert_eq!(1, calls(&import_map_config_reader.find_root_calls));
}
