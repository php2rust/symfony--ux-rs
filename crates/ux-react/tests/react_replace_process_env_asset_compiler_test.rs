//! `ReactReplaceProcessEnvAssetCompiler`, which upstream does not test,
//! against `data/replace_process_env.json` (`scripts/record.sh
//! react-replace-process-env`): what PHP's compiler gives.
//!
//! Upstream: symfony/ux-react src/AssetMapper/ReactReplaceProcessEnvAssetCompiler.php

use std::iter;
#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets and services as Arc"
)]
use std::sync::Arc;

use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_asset_mapper::compiler::AssetCompilerInterface as _;
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, MappedAssetArgs, Result};
use symfony_ux_react::asset_mapper::react_replace_process_env_asset_compiler::ReactReplaceProcessEnvAssetCompiler;

/// The recording.
#[fixture]
#[once]
fn data() -> Json {
    serde_json::from_str(include_str!("data/replace_process_env.json")).unwrap()
}

/// `new MappedAsset($file, $dist.'/'.$file)`, in this crate's `assets/dist`.
fn dist_asset(file: &str) -> MappedAsset {
    MappedAsset::with(
        file.as_bytes(),
        MappedAssetArgs {
            source_path: Some(
                format!("{}/assets/dist/{file}", env!("CARGO_MANIFEST_DIR")).into_bytes(),
            ),
            ..MappedAssetArgs::default()
        },
    )
}

/// An asset mapper the compiler does not call.
struct NoAssetMapper;

#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets as Arc"
)]
impl AssetMapperInterface for NoAssetMapper {
    fn get_asset(&self, _logical_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(iter::empty())
    }

    fn get_asset_from_source_path(&self, _source_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn get_public_path(&self, _logical_path: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

#[rstest]
#[case::render_controller("render_controller.js")]
#[case::other_file("loader.js")]
fn supports(data: &Json, #[case] file: &str) {
    let asset = dist_asset(file);

    assert_eq!(
        data["supports"][file].as_bool().unwrap(),
        ReactReplaceProcessEnvAssetCompiler::new(true).supports(&asset)
    );
}

#[rstest]
#[case::none_debug(0)]
#[case::none(1)]
#[case::one_debug(2)]
#[case::one(3)]
#[case::two_debug(4)]
#[case::two(5)]
fn compile(data: &Json, #[case] index: usize) {
    let case = &data["compile"][index];
    let debug = case[1].as_bool().unwrap();
    let content = case[2].as_str().unwrap();
    let asset = dist_asset("render_controller.js");

    let compiled = ReactReplaceProcessEnvAssetCompiler::new(debug)
        .compile(content.as_bytes(), &asset, &NoAssetMapper)
        .unwrap();

    assert_eq!(case[3].as_str().unwrap().as_bytes(), compiled.as_slice());
}
