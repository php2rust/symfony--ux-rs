//! Port of tests/AssetMapper/ReactControllerLoaderAssetCompilerTest.php.
//!
//! Upstream: symfony/ux-react tests/AssetMapper/ReactControllerLoaderAssetCompilerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets as Arc"
)]

use std::sync::{Arc, Mutex};
use std::{fs, iter};

use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, MappedAssetArgs, Result};
use symfony_finder::fs::realpath;
use symfony_ux_react::asset_mapper::react_controller_loader_asset_compiler::ReactControllerLoaderAssetCompiler;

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
        if path.contains("MyReactController") {
            return Ok(Some(mapped_asset(
                b"MyReactController.js",
                b"/project/assets/react/controllers/MyReactController.js",
                b"/assets/react/controllers/MyReactController.js",
            )));
        }
        if path.contains("DeeperReactController") {
            return Ok(Some(mapped_asset(
                b"subdir/DeeperReactController.js",
                b"/project/assets/react/controllers/subdir/DeeperReactController.js",
                b"/assets/react/controllers/subdir/DeeperReactController.js",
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

    let compiler = ReactControllerLoaderAssetCompiler::new(
        format!("{DIR}/fixtures/react/controllers"),
        vec![b"*.js".to_vec()],
    );

    let loader_asset = MappedAsset::with(
        b"loader.js",
        MappedAssetArgs {
            source_path: Some(b"/project/assets/vendor/StimulusBundle/loader.js".to_vec()),
            public_path_without_digest: Some(b"/assets/symfony/ux-react/loader.js".to_vec()),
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
        real("/fixtures/react/controllers/MyReactController.js"),
        real("/fixtures/react/controllers/subdir/DeeperReactController.js"),
    ];
    expected.sort();
    assert_eq!(expected, calls);

    assert!(
        compiled_contents
            .contains("from '../../react/controllers/subdir/DeeperReactController.js';")
    );
    assert!(compiled_contents.contains("from '../../react/controllers/MyReactController.js';"));
    assert!(compiled_contents.contains("export const components = {\""));
    assert!(compiled_contents.contains("\"subdir/DeeperReactController\": component_"));
}
