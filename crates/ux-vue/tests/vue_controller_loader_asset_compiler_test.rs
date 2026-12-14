//! Port of tests/AssetMapper/VueControllerLoaderAssetCompilerTest.php.
//! The mock of `AssetMapperInterface` counts its
//! `getAssetFromSourcePath()` calls (`expects($this->exactly(2))`) and
//! checks their argument (`with($this->logicalOr(...))`).
//!
//! Upstream: symfony/ux-vue tests/AssetMapper/VueControllerLoaderAssetCompilerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets and services as Arc"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, iter};

use rstest::rstest;
use symfony_asset_mapper::compiler::AssetCompilerInterface as _;
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, MappedAssetArgs, Result};
use symfony_finder::fs::realpath;
use symfony_ux_vue::asset_mapper::vue_controller_loader_asset_compiler::VueControllerLoaderAssetCompiler;

/// `__DIR__` (tests/AssetMapper).
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// `new MappedAsset($logicalPath, $sourcePath, publicPathWithoutDigest: $publicPath)`.
fn mapped_asset(logical_path: &str, source_path: &str, public_path: &str) -> Arc<MappedAsset> {
    Arc::new(MappedAsset::with(
        logical_path.as_bytes(),
        MappedAssetArgs {
            source_path: Some(source_path.as_bytes().to_vec()),
            public_path_without_digest: Some(public_path.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    ))
}

/// The mock of `AssetMapperInterface`.
#[derive(Default)]
struct AssetMapperMock {
    calls: AtomicUsize,
}

impl AssetMapperInterface for AssetMapperMock {
    fn get_asset(&self, _logical_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        panic!("getAsset() is not expected");
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(iter::empty())
    }

    fn get_asset_from_source_path(&self, source_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let expected = [
            "/fixtures/vue/controllers/MyVueController.js",
            "/fixtures/vue/controllers/subdir/DeeperVueController.js",
        ]
        .map(|path| realpath(format!("{DIR}{path}").as_bytes()));
        assert!(
            expected
                .iter()
                .any(|path| path.as_deref() == Some(source_path)),
            "Unexpected source path: {}",
            String::from_utf8_lossy(source_path)
        );

        let source_path = String::from_utf8_lossy(source_path);
        if source_path.contains("MyVueController") {
            return Ok(Some(mapped_asset(
                "MyVueController.js",
                "/project/assets/vue/controllers/MyVueController.js",
                "/assets/vue/controllers/MyVueController.js",
            )));
        }
        if source_path.contains("DeeperVueController") {
            return Ok(Some(mapped_asset(
                "subdir/DeeperVueController.js",
                "/project/assets/vue/controllers/subdir/DeeperVueController.js",
                "/assets/vue/controllers/subdir/DeeperVueController.js",
            )));
        }
        panic!("Unexpected source path: {source_path}");
    }

    fn get_public_path(&self, _logical_path: &[u8]) -> Result<Option<Vec<u8>>> {
        panic!("getPublicPath() is not expected");
    }
}

#[rstest]
fn testCompileDynamicallyAddsContents() {
    let asset_mapper = AssetMapperMock::default();

    let compiler = VueControllerLoaderAssetCompiler::new(
        format!("{DIR}/fixtures/vue/controllers").into_bytes(),
        vec![b"*.js".to_vec()],
    );
    let loader_asset = mapped_asset(
        "loader.js",
        "/project/assets/vendor/StimulusBundle/loader.js",
        "/assets/symfony/ux-vue/loader.js",
    );
    let starting_contents = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/dist/loader.js"
    ))
    .unwrap();
    let compiled_contents = compiler
        .compile(&starting_contents, &loader_asset, &asset_mapper)
        .unwrap();
    let compiled_contents = String::from_utf8(compiled_contents).unwrap();

    assert_eq!(2, asset_mapper.calls.load(Ordering::SeqCst));
    assert!(
        compiled_contents.contains("from '../../vue/controllers/subdir/DeeperVueController.js';")
    );
    assert!(compiled_contents.contains("from '../../vue/controllers/MyVueController.js';"));
    assert!(compiled_contents.contains("export const components = {\""));
    assert!(compiled_contents.contains("\"subdir/DeeperVueController\": component_"));
}
