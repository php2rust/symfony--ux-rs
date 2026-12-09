//! Port of tests/AssetMapper/StimulusLoaderJavaScriptCompilerTest.php.
//!
//! Upstream: symfony/stimulus-bundle tests/AssetMapper/StimulusLoaderJavaScriptCompilerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets and services as Arc"
)]

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::path;
use rstest::{fixture, rstest};
use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{MappedAsset, MappedAssetArgs};
use symfony_stimulus_bundle::asset_mapper::Result;
use symfony_stimulus_bundle::asset_mapper::controllers_map_generator::{
    ControllersMap, ControllersMapInterface,
};
use symfony_stimulus_bundle::asset_mapper::mapped_controller_asset::MappedControllerAsset;
use symfony_stimulus_bundle::asset_mapper::stimulus_loader_java_script_compiler::StimulusLoaderJavaScriptCompiler;

use crate::asset_mapper_doubles::AssetMapperDouble;

/// The mocked `ControllersMapGenerator`: a fixed map, counting
/// `getControllersMap()` calls.
struct ControllersMapDouble {
    map: Vec<(&'static str, &'static str, bool)>,
    calls: AtomicUsize,
}

impl ControllersMapInterface for ControllersMapDouble {
    fn get_controllers_map(&self) -> Result<ControllersMap> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self
            .map
            .iter()
            .map(|(name, public_path, is_lazy)| {
                (
                    name.as_bytes().to_vec(),
                    MappedControllerAsset::new(
                        Arc::new(create_asset(public_path)),
                        *is_lazy,
                        Vec::new(),
                    ),
                )
            })
            .collect())
    }

    fn get_controllers_json_path(&self) -> Vec<u8> {
        Vec::new()
    }

    fn get_controller_paths(&self) -> Vec<Vec<u8>> {
        Vec::new()
    }
}

/// `createAsset($publicPath)`.
fn create_asset(public_path: &str) -> MappedAsset {
    let basename = path::basename(public_path.as_bytes()).to_vec();
    MappedAsset::with(
        basename,
        MappedAssetArgs {
            source_path: Some(format!("/path/to/project/{public_path}").into_bytes()),
            public_path_without_digest: Some(public_path.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    )
}

/// `file_get_contents(__DIR__.'/../../assets/dist/loader.js')`.
#[fixture]
fn starting_contents() -> Vec<u8> {
    fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/dist/loader.js"
    ))
    .unwrap()
}

#[rstest]
fn testCompileDynamicallyAddsContents(starting_contents: Vec<u8>) {
    let controller_map_generator = Arc::new(ControllersMapDouble {
        map: vec![
            ("foo", "/assets/controllers/foo-controller.js", false),
            ("bar", "/assets/controllers/bar-controller.js", true),
            ("in-root", "/assets/in-root_controller.js", false),
            (
                "deeper-package",
                "/assets/some-vendor/fake-package/deeper-package-controller.js",
                true,
            ),
        ],
        calls: AtomicUsize::new(0),
    });

    let compiler = StimulusLoaderJavaScriptCompiler::new(controller_map_generator.clone(), true);
    let loader_asset = create_asset("/assets/symfony/stimulus-bundle/loader.js");

    let compiled_contents = String::from_utf8(
        compiler
            .compile(
                &starting_contents,
                &loader_asset,
                &AssetMapperDouble::default(),
            )
            .unwrap(),
    )
    .unwrap();
    assert!(
        compiled_contents
            .contains(r#"import controller_0 from "../../controllers/foo-controller.js";"#)
    );
    assert!(
        compiled_contents.contains(r#"import controller_1 from "../../in-root_controller.js";"#)
    );
    assert!(compiled_contents.contains(
        r#"export const eagerControllers = {"foo": controller_0, "in-root": controller_1};"#
    ));

    assert!(compiled_contents.contains(
        r#"export const lazyControllers = {"bar": () => import("../../controllers/bar-controller.js"), "deeper-package": () => import("../../some-vendor/fake-package/deeper-package-controller.js")};"#
    ));

    // all 4 controllers should be dependencies
    assert_eq!(4, loader_asset.dependencies().len());
    assert_eq!(1, controller_map_generator.calls.load(Ordering::SeqCst));
}

#[rstest]
fn testDebugModeIsSetCorrectly(starting_contents: Vec<u8>) {
    let controller_map_generator = Arc::new(ControllersMapDouble {
        map: Vec::new(),
        calls: AtomicUsize::new(0),
    });

    let loader_asset = create_asset("/assets/symfony/stimulus-bundle/loader.js");

    let compiler = StimulusLoaderJavaScriptCompiler::new(controller_map_generator.clone(), true);
    let compiled_contents = compiler
        .compile(
            &starting_contents,
            &loader_asset,
            &AssetMapperDouble::default(),
        )
        .unwrap();
    assert!(
        String::from_utf8_lossy(&compiled_contents).contains("const isApplicationDebug = true;")
    );

    let compiler = StimulusLoaderJavaScriptCompiler::new(controller_map_generator, false);
    let compiled_contents = compiler
        .compile(
            &starting_contents,
            &loader_asset,
            &AssetMapperDouble::default(),
        )
        .unwrap();
    assert!(
        String::from_utf8_lossy(&compiled_contents).contains("const isApplicationDebug = false;")
    );
}
