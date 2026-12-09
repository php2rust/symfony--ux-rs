//! Port of `Symfony\UX\StimulusBundle\AssetMapper\AutoImportLocator`:
//! finds the `MappedAsset` for an "autoimport" string of
//! `controllers.json`.
//!
//! Upstream: symfony/stimulus-bundle src/AssetMapper/AutoImportLocator.php

use std::borrow::Cow;
#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
)]
use std::sync::Arc;

use php_value::path;
use symfony_asset_mapper::AssetMapperInterface;
use symfony_asset_mapper::import_map::ImportMapConfig;
use symfony_finder::fs;

use super::mapped_controller_auto_import::MappedControllerAutoImport;
use super::{Error, Result};
use crate::ux::ux_package_metadata::UxPackageMetadata;

/// `locateAutoImport()`, the method `ControllersMapGenerator` calls (a
/// trait, as its tests stub the class).
pub trait LocateAutoImport: Send + Sync {
    /// `locateAutoImport($path, $packageMetadata)`.
    ///
    /// # Errors
    ///
    /// Upstream's `\LogicException`s, and the asset mapper's exceptions.
    fn locate_auto_import(
        &self,
        path: &[u8],
        package_metadata: &UxPackageMetadata,
    ) -> Result<MappedControllerAutoImport>;
}

/// `AutoImportLocator`.
#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
)]
pub struct AutoImportLocator {
    import_map_config_reader: Arc<dyn ImportMapConfig>,
    asset_mapper: Arc<dyn AssetMapperInterface>,
}

impl AutoImportLocator {
    /// `new AutoImportLocator($importMapConfigReader, $assetMapper)`.
    #[expect(
        clippy::disallowed_types,
        reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
    )]
    pub fn new(
        import_map_config_reader: Arc<dyn ImportMapConfig>,
        asset_mapper: Arc<dyn AssetMapperInterface>,
    ) -> Self {
        Self {
            import_map_config_reader,
            asset_mapper,
        }
    }
}

fn lossy(bytes: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

fn invalid(path: &[u8]) -> Error {
    Error::logic(format!("The autoimport \"{}\" is not valid.", lossy(path)))
}

impl LocateAutoImport for AutoImportLocator {
    // parts of this method are duplicated & adapted from UxControllersTwigRuntime
    fn locate_auto_import(
        &self,
        path: &[u8],
        package_metadata: &UxPackageMetadata,
    ) -> Result<MappedControllerAutoImport> {
        // see if this is a mapped asset path
        if let Some(asset) = self.asset_mapper.get_asset(path)? {
            return Ok(MappedControllerAutoImport::new(asset.source_path()?, false));
        }

        if !path.contains(&b'/') {
            return Err(invalid(path));
        }

        let start = path.iter().position(|&c| c != b'@').unwrap_or(path.len());
        let parts: Vec<&[u8]> = path[start..].split(|&c| c == b'/').collect();
        if parts.len() < 2 {
            return Err(invalid(path));
        }
        let package = parts[..2].join(&b'/');
        let file = parts[2..].join(&b'/');

        if package == package_metadata.package_name.as_bytes() {
            // this is a file local to the ux package
            let package_directory = path::from_path(&package_metadata.package_directory);
            let file_path = [package_directory.as_slice(), b"/", &file].concat();
            if !fs::is_file(&file_path) {
                return Err(Error::logic(format!(
                    "An \"autoimport\" in \"controllers.json\" refers to \"{}\". This path could not be found in the asset mapper and the file \"{}\" does not exist in the package path \"{}\". And so, the file cannot be loaded.",
                    lossy(path),
                    lossy(&file_path),
                    lossy(&package_directory)
                )));
            }

            let Some(asset) = self.asset_mapper.get_asset_from_source_path(&file_path)? else {
                return Err(Error::logic(format!(
                    "An \"autoimport\" in \"controllers.json\" refers to \"{}\". This file was found, but the path is not in the asset mapper. And so, the file cannot be loaded. This is a misconfiguration with the bundle providing this.",
                    lossy(path)
                )));
            };

            return Ok(MappedControllerAutoImport::new(asset.source_path()?, false));
        }

        if self
            .import_map_config_reader
            .find_root_import_map_entry(path)?
            .is_none()
        {
            return Err(Error::logic(format!(
                "The autoimport \"{p}\" could not be found in importmap.php. Try running \"php bin/console importmap:require {p}\".",
                p = lossy(path)
            )));
        }

        Ok(MappedControllerAutoImport::new(path, true))
    }
}
