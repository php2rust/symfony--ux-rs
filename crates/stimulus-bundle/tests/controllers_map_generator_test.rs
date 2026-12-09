//! Port of tests/AssetMapper/ControllersMapGeneratorTest.php, over a copy
//! of the package's `tests/fixtures/assets` and `tests/fixtures/vendor`.
//!
//! Upstream: symfony/stimulus-bundle tests/AssetMapper/ControllersMapGeneratorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets and services as Arc"
)]

use std::fs;
use std::sync::Arc;

use rstest::{fixture, rstest};
use symfony_asset_mapper::MappedAsset;
use symfony_stimulus_bundle::asset_mapper::Result;
use symfony_stimulus_bundle::asset_mapper::auto_import_locator::LocateAutoImport;
use symfony_stimulus_bundle::asset_mapper::controllers_map_generator::{
    ControllersMapGenerator, ControllersMapInterface,
};
use symfony_stimulus_bundle::asset_mapper::mapped_controller_auto_import::MappedControllerAutoImport;
use symfony_stimulus_bundle::ux::ux_package_metadata::UxPackageMetadata;
use symfony_stimulus_bundle::ux::ux_package_reader::UxPackageReader;

use crate::asset_mapper_doubles::{AssetMapperDouble, mapped_asset};

/// `__DIR__.'/../fixtures'`.
#[fixture]
fn fixtures() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures").to_owned()
}

/// The stubbed `AutoImportLocator`: `'/path/to'.$path`, not bare.
struct AutoImportLocatorStub;

impl LocateAutoImport for AutoImportLocatorStub {
    fn locate_auto_import(
        &self,
        path: &[u8],
        _package_metadata: &UxPackageMetadata,
    ) -> Result<MappedControllerAutoImport> {
        Ok(MappedControllerAutoImport::new(
            [b"/path/to".as_slice(), path].concat(),
            false,
        ))
    }
}

/// The logical path after `/assets/` (Windows slashes replaced).
fn after_assets(path: &[u8]) -> Vec<u8> {
    let path: Vec<u8> = path
        .iter()
        .map(|&c| if c == b'\\' { b'/' } else { c })
        .collect();
    let assets_position = path
        .windows(8)
        .position(|w| w == b"/assets/")
        .unwrap_or_default();
    path[assets_position + 1..].to_vec()
}

fn names(map: &[(Vec<u8>, impl Sized)]) -> Vec<String> {
    map.iter()
        .map(|(name, _)| String::from_utf8_lossy(name).into_owned())
        .collect()
}

fn get<'a, T>(map: &'a [(Vec<u8>, T)], name: &str) -> &'a T {
    &map.iter()
        .find(|(n, _)| n.as_slice() == name.as_bytes())
        .unwrap_or_else(|| panic!("no controller {name}"))
        .1
}

#[rstest]
fn testGetControllersMap(fixtures: String) {
    let mapper = AssetMapperDouble::default().on_source_path(|path| {
        let logical_path: Vec<u8> = if path.ends_with(b"package-controller-first.js") {
            b"fake-vendor/ux-package1/package-controller-first.js".to_vec()
        } else if path.ends_with(b"package-controller-second.js") {
            b"fake-vendor/ux-package1/package-controller-second.js".to_vec()
        } else if path.ends_with(b"package-hello-controller.js") {
            b"fake-vendor/ux-package2/package-hello-controller.js".to_vec()
        } else if path.ends_with(b"other-controller.ts") {
            return None;
        } else {
            after_assets(path)
        };

        let content: Option<&[u8]> = if path.ends_with(b"minified-controller.js") {
            Some(br#"import{Controller}from"@hotwired/stimulus";export default class extends Controller{}"#)
        } else {
            None
        };

        Some(mapped_asset(&logical_path, path, content))
    });

    let package_reader = UxPackageReader::new(&fixtures);

    let generator = ControllersMapGenerator::new(
        Arc::new(mapper),
        package_reader,
        vec![
            format!("{fixtures}/assets/controllers").into_bytes(),
            format!("{fixtures}/assets/more-controllers").into_bytes(),
        ],
        format!("{fixtures}/assets/controllers.json"),
        Some(Arc::new(AutoImportLocatorStub)),
    );

    let map = generator.get_controllers_map().unwrap();
    // + 2 UX controllers from controllers.json (1 disabled)
    // + 12 custom controllers (1 file is not a controller, 1 is overridden)
    assert_eq!(14, map.len());
    let mut package_names = names(&map);
    package_names.sort();
    assert_eq!(
        vec![
            "bye",
            "excluded",
            "fake-vendor--ux-package1--controller-second",
            "fake-vendor--ux-package2--hello-controller",
            "hello",
            "hello-with-dashes",
            "hello-with-underscores",
            "minified",
            "other",
            "preserved-comment",
            "subdir--deeper",
            "subdir--deeper-with-dashes",
            "subdir--deeper-with-underscores",
            "typescript",
        ],
        package_names
    );

    let controller_second = get(&map, "fake-vendor--ux-package1--controller-second");
    assert_eq!(
        b"fake-vendor/ux-package1/package-controller-second.js".as_slice(),
        controller_second.asset.logical_path
    );
    // lazy from user's controller.json
    assert!(controller_second.is_lazy);
    assert_eq!(4, controller_second.auto_imports.len());

    let hello_controller_from_package = get(&map, "fake-vendor--ux-package2--hello-controller");
    assert_eq!(
        b"fake-vendor/ux-package2/package-hello-controller.js".as_slice(),
        hello_controller_from_package.asset.logical_path
    );
    assert!(!hello_controller_from_package.is_lazy);

    let hello_controller = get(&map, "hello");
    let source = fs::read_to_string(
        String::from_utf8_lossy(hello_controller.asset.source_path().unwrap()).as_ref(),
    )
    .unwrap();
    assert!(source.contains("hello-controller.js override"));
    assert!(!hello_controller.is_lazy);

    // lazy from stimulusFetch comment
    assert!(get(&map, "bye").is_lazy);
    assert!(get(&map, "other").is_lazy);
    assert!(get(&map, "minified").is_lazy);
    assert!(get(&map, "preserved-comment").is_lazy);
}

#[rstest]
fn testGetControllersMapThrowsOnUnmappedController(fixtures: String) {
    let mapper = AssetMapperDouble::default().on_source_path(|path| {
        if path.ends_with(b"excluded-controller.js") {
            return None;
        }

        Some(mapped_asset(&after_assets(path), path, None))
    });

    let generator = ControllersMapGenerator::new(
        Arc::new(mapper),
        UxPackageReader::new(&fixtures),
        vec![format!("{fixtures}/assets/more-controllers").into_bytes()],
        format!("{fixtures}/assets/nonexistent.json"),
        Some(Arc::new(AutoImportLocatorStub)),
    );

    let error = generator.get_controllers_map().unwrap_err();
    assert_eq!("RuntimeException", error.class());
    assert!(error.message().contains(
        "Could not find an asset mapper path that points to the \"excluded\" controller."
    ));
}

#[rstest]
fn testCustomControllersAreSortedByName(fixtures: String) {
    let mapper = AssetMapperDouble::default().on_source_path(|path| {
        let asset: Arc<MappedAsset> = mapped_asset(&after_assets(path), path, None);
        Some(asset)
    });

    let generator = ControllersMapGenerator::new(
        Arc::new(mapper),
        UxPackageReader::new(&fixtures),
        vec![format!("{fixtures}/assets/controllers").into_bytes()],
        format!("{fixtures}/assets/controllers.json"),
        Some(Arc::new(AutoImportLocatorStub)),
    );

    let custom_controllers: Vec<String> = names(&generator.get_controllers_map().unwrap())
        .into_iter()
        .filter(|name| !name.starts_with("fake-vendor--"))
        .collect();

    assert_eq!(
        vec![
            "bye",
            "hello",
            "hello-with-dashes",
            "hello-with-underscores",
            "preserved-comment",
            "subdir--deeper",
            "subdir--deeper-with-dashes",
            "subdir--deeper-with-underscores",
            "typescript",
        ],
        custom_controllers
    );
}
