//! Port of tests/AssetMapper/VueControllerLoaderAssetCompilerTest.php.
//!
//! Upstream: symfony/ux-vue tests/AssetMapper/VueControllerLoaderAssetCompilerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets as Arc"
)]

use std::sync::{Arc, Mutex};
use std::{fs, iter};

use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, MappedAssetArgs, Result};
use symfony_finder::fs::realpath;
use symfony_ux_vue::asset_mapper::vue_controller_loader_asset_compiler::VueControllerLoaderAssetCompiler;

/// `__DIR__.'/..'`: the `tests` directory (this file is not in
/// `tests/AssetMapper`).
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// `new MappedAsset($logicalPath, $sourcePath, publicPathWithoutDigest: $public)`.
fn mapped_asset(logical_path: &[u8], source_path: &[u8], public: &[u8]) -> Arc<MappedAsset> {
    Arc::new(MappedAsset::with(
        logical_path,
        MappedAssetArgs {
            source_path: Some(source_path.to_vec()),
            public_path_without_digest: Some(public.to_vec()),
            ..MappedAssetArgs::default()
        },
    ))
}

/// `$this->createMock(AssetMapperInterface::class)`: records the
/// `getAssetFromSourcePath()` calls and answers with upstream's callback.
#[derive(Default)]
struct AssetMapperMock {
    source_paths: Mutex<Vec<Vec<u8>>>,
}

impl AssetMapperInterface for AssetMapperMock {
    fn get_asset(&self, _logical_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(iter::empty())
    }

    fn get_asset_from_source_path(&self, source_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        self.source_paths
            .lock()
            .expect("the mock is not poisoned")
            .push(source_path.to_vec());
        let path = String::from_utf8_lossy(source_path);
        if path.contains("MyVueController") {
            return Ok(Some(mapped_asset(
                b"MyVueController.js",
                b"/project/assets/vue/controllers/MyVueController.js",
                b"/assets/vue/controllers/MyVueController.js",
            )));
        }
        if path.contains("DeeperVueController") {
            return Ok(Some(mapped_asset(
                b"subdir/DeeperVueController.js",
                b"/project/assets/vue/controllers/subdir/DeeperVueController.js",
                b"/assets/vue/controllers/subdir/DeeperVueController.js",
            )));
        }
        panic!("Unexpected source path: {path}");
    }

    fn get_public_path(&self, _logical_path: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

/// `realpath(__DIR__.'/..'.$path)`.
fn real(path: &str) -> Vec<u8> {
    realpath(format!("{DIR}{path}").as_bytes()).expect("fixture")
}

#[test]
fn testCompileDynamicallyAddsContents() {
    let asset_mapper = AssetMapperMock::default();

    let compiler = VueControllerLoaderAssetCompiler::new(
        format!("{DIR}/fixtures/vue/controllers"),
        vec![b"*.js".to_vec()],
    );

    let loader_asset = MappedAsset::with(
        b"loader.js",
        MappedAssetArgs {
            source_path: Some(b"/project/assets/vendor/StimulusBundle/loader.js".to_vec()),
            public_path_without_digest: Some(b"/assets/symfony/ux-vue/loader.js".to_vec()),
            ..MappedAssetArgs::default()
        },
    );
    let starting_contents = fs::read(format!("{DIR}/../assets/dist/loader.js")).unwrap();

    let compiled_contents = compiler
        .compile(&starting_contents, &loader_asset, &asset_mapper)
        .unwrap();
    let compiled_contents = String::from_utf8_lossy(&compiled_contents);

    // ->expects($this->exactly(2))->with($this->logicalOr(...))
    let mut calls = asset_mapper
        .source_paths
        .into_inner()
        .expect("the mock is not poisoned");
    calls.sort();
    let mut expected = vec![
        real("/fixtures/vue/controllers/MyVueController.js"),
        real("/fixtures/vue/controllers/subdir/DeeperVueController.js"),
    ];
    expected.sort();
    assert_eq!(expected, calls);

    assert!(
        compiled_contents.contains("from '../../vue/controllers/subdir/DeeperVueController.js';")
    );
    assert!(compiled_contents.contains("from '../../vue/controllers/MyVueController.js';"));
    assert!(compiled_contents.contains("export const components = {\""));
    assert!(compiled_contents.contains("\"subdir/DeeperVueController\": component_"));
}
