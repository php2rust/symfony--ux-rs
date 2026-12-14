//! Port of `Symfony\UX\React\AssetMapper\ReactControllerLoaderAssetCompiler`:
//! compiles the package's `components.js` to import the React controller
//! components of the controllers directory.
//!
//! The package's assets are this crate's `assets/dist` (upstream's built
//! JavaScript, kept as is). symfony-asset-mapper has `AssetDependency`
//! (`class_exists()` is true), so the import paths are made from the
//! public paths.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-react src/AssetMapper/ReactControllerLoaderAssetCompiler.php

#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
)]
use std::sync::Arc;

use php_value::path::dirname;
use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{AssetMapperInterface, Class, Error, MappedAsset, Result};
use symfony_filesystem::Path;
use symfony_finder::{Args, Finder, fs};

/// `ReactControllerLoaderAssetCompiler::class`.
pub const CLASS: &str = "Symfony\\UX\\React\\AssetMapper\\ReactControllerLoaderAssetCompiler";

/// `realpath(__DIR__.'/../../assets/dist/components.js')`.
const COMPONENTS_JS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist/components.js");

/// `ReactControllerLoaderAssetCompiler`.
#[derive(Debug, Clone)]
pub struct ReactControllerLoaderAssetCompiler {
    controller_path: Vec<u8>,
    name_globs: Vec<Vec<u8>>,
}

impl ReactControllerLoaderAssetCompiler {
    /// `new ReactControllerLoaderAssetCompiler($controllerPath, $nameGlobs)`.
    #[must_use]
    pub const fn new(controller_path: Vec<u8>, name_globs: Vec<Vec<u8>>) -> Self {
        Self {
            controller_path,
            name_globs,
        }
    }

    /// `findControllerAssets($assetMapper)`: each controller file's
    /// asset, by its path relative to the controllers directory without
    /// its extension, in the order Finder gives them.
    #[expect(
        clippy::disallowed_types,
        reason = "symfony-asset-mapper shares assets as Arc"
    )]
    fn find_controller_assets(
        &self,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Vec<(Vec<u8>, Arc<MappedAsset>)>> {
        if !fs::file_exists(&self.controller_path) {
            return Ok(Vec::new());
        }

        let mut finder = Finder::new();
        finder
            .r#in(self.controller_path.as_slice())
            .map_err(|e| finder_error(&e))?
            .files()
            .name(Args(self.name_globs.clone()));

        let mut assets: Vec<(Vec<u8>, Arc<MappedAsset>)> = Vec::new();
        for file in finder.get_iterator().map_err(|e| finder_error(&e))? {
            let file = file.map_err(|e| finder_error(&e))?;
            let real_path = file.get_real_path().unwrap_or_default();
            let Some(asset) = asset_mapper.get_asset_from_source_path(&real_path)? else {
                return Err(Error::new(
                    Class::PhpLogic,
                    format!(
                        "Could not find an asset mapper path for the React controller file \"{}\".",
                        String::from_utf8_lossy(&real_path)
                    ),
                ));
            };

            let name = file.get_relative_pathname();
            let extension = file.get_extension();
            let name = name[..name.len().saturating_sub(extension.len() + 1)].to_vec();
            // $assets[$name] = $asset
            match assets.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = asset,
                None => assets.push((name, asset)),
            }
        }

        Ok(assets)
    }
}

/// A Finder exception, as the compiler lets it through.
fn finder_error(error: &symfony_finder::Error) -> Error {
    Error::new(Class::InvalidArgument, error.to_string())
}

impl AssetCompilerInterface for ReactControllerLoaderAssetCompiler {
    fn supports(&self, asset: &MappedAsset) -> bool {
        let components_js = fs::realpath(COMPONENTS_JS.as_bytes());
        asset
            .source_path()
            .is_ok_and(|source| components_js.as_deref() == Some(source))
    }

    fn compile(
        &self,
        _content: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Vec<u8>> {
        let mut import_lines: Vec<Vec<u8>> = Vec::new();
        let mut component_parts: Vec<Vec<u8>> = Vec::new();
        for (name, mapped_asset) in self.find_controller_assets(asset_mapper)? {
            let controller_public_path = mapped_asset.public_path_without_digest()?;
            let loader_public_path = asset.public_path_without_digest()?;
            let relative_import_path =
                Path::make_relative(controller_public_path, &dirname(loader_public_path))?;

            let controller_name_for_variable = format!("component_{}", component_parts.len());
            import_lines.push(
                [
                    format!("import {controller_name_for_variable} from '").as_bytes(),
                    &relative_import_path,
                    b"';",
                ]
                .concat(),
            );
            component_parts.push(
                [
                    b"\"".as_slice(),
                    &Path::normalize(&name),
                    format!("\": {controller_name_for_variable}").as_bytes(),
                ]
                .concat(),
            );
        }

        let import_code = import_lines.join(&b'\n');
        let components_json = [
            b"{".as_slice(),
            &component_parts.join(b", ".as_slice()),
            b"}",
        ]
        .concat();

        Ok([
            import_code.as_slice(),
            b"\nexport const components = ",
            &components_json,
            b";",
        ]
        .concat())
    }
}
