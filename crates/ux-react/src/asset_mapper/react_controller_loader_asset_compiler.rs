//! Port of `Symfony\UX\React\AssetMapper\ReactControllerLoaderAssetCompiler`:
//! compiles the package's `components.js` file to dynamically import the
//! React controller components.
//!
//! symfony/asset-mapper's `AssetDependency` class exists (the
//! `@legacy` Symfony 6.3 branch is left out): the import paths are
//! relative between the public paths. symfony/finder is installed.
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

/// `__DIR__.'/../../assets/dist/components.js'`.
const COMPONENTS_JS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist/components.js");

/// `ReactControllerLoaderAssetCompiler::class`.
pub const CLASS: &str = "Symfony\\UX\\React\\AssetMapper\\ReactControllerLoaderAssetCompiler";

/// `class ReactControllerLoaderAssetCompiler implements
/// AssetCompilerInterface`.
#[derive(Debug, Clone)]
pub struct ReactControllerLoaderAssetCompiler {
    controller_path: Vec<u8>,
    name_globs: Vec<Vec<u8>>,
}

impl ReactControllerLoaderAssetCompiler {
    /// `new ReactControllerLoaderAssetCompiler($controllerPath, $nameGlobs)`.
    #[must_use]
    pub fn new(controller_path: impl Into<Vec<u8>>, name_globs: Vec<Vec<u8>>) -> Self {
        Self {
            controller_path: controller_path.into(),
            name_globs,
        }
    }

    /// `findControllerAssets($assetMapper)`: the assets of the files
    /// under the controller path that match the name globs, by their
    /// relative path without the extension.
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
            .r#in(Args(vec![self.controller_path.clone()]))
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
            let name = name[..name.len().saturating_sub(file.get_extension().len() + 1)].to_vec();
            // $assets[$name] = $asset
            match assets.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = asset,
                None => assets.push((name, asset)),
            }
        }

        Ok(assets)
    }
}

/// A Finder exception, as the compiler throws it.
fn finder_error(error: &symfony_finder::Error) -> Error {
    let class = match *error {
        symfony_finder::Error::InvalidArgument(_) | symfony_finder::Error::DirectoryNotFound(_) => {
            Class::InvalidArgument
        }
        _ => Class::PhpRuntime,
    };
    Error::new(class, error.to_string())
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
            let mut line = format!("import {controller_name_for_variable} from '").into_bytes();
            line.extend_from_slice(&relative_import_path);
            line.extend_from_slice(b"';");
            import_lines.push(line);

            let mut part = b"\"".to_vec();
            part.extend_from_slice(&Path::normalize(&name));
            part.extend_from_slice(format!("\": {controller_name_for_variable}").as_bytes());
            component_parts.push(part);
        }

        let import_code = import_lines.join(&b"\n"[..]);
        let mut components_json = b"{".to_vec();
        components_json.extend_from_slice(&component_parts.join(&b", "[..]));
        components_json.push(b'}');

        let mut out = import_code;
        out.extend_from_slice(b"\nexport const components = ");
        out.extend_from_slice(&components_json);
        out.push(b';');
        Ok(out)
    }
}
