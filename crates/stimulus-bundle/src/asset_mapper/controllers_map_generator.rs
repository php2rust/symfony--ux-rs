//! Port of `Symfony\UX\StimulusBundle\AssetMapper\ControllersMapGenerator`
//! (internal): finds all Stimulus controllers in the project and in
//! `controllers.json`.
//!
//! The map is a list of `(name, controller)` pairs in PHP's array order:
//! `array_merge()` of the UX controllers and the custom ones, where a
//! later controller of the same name replaces the earlier one in place.
//!
//! Upstream: symfony/stimulus-bundle src/AssetMapper/ControllersMapGenerator.php

use std::sync::{Arc, LazyLock};

use php_pcre::Pcre;
use php_value::{Key, PhpArray, Value, json, path};
use symfony_asset_mapper::{AssetMapperInterface, Class};
use symfony_filesystem::Filesystem;
use symfony_finder::{Finder, fs};

use super::auto_import_locator::LocateAutoImport;
use super::mapped_controller_asset::MappedControllerAsset;
use super::{Error, Result};
use crate::ux::ux_package_metadata::UxPackageMetadata;
use crate::ux::ux_package_reader::UxPackageReader;

const FILENAME_REGEX: &[u8] = br"/^.*[-_](controller\.[jt]s)$/";

static FILENAME: LazyLock<Option<Pcre>> = LazyLock::new(|| Pcre::new(FILENAME_REGEX).ok());
static LAZY_FETCH: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br"/\/\*!?\s*stimulusFetch:\s*'lazy'\s*\*\//i").ok());

/// The controllers, by name, in PHP's array order.
pub type ControllersMap = Vec<(Vec<u8>, MappedControllerAsset)>;

/// What `StimulusLoaderJavaScriptCompiler` asks the generator (a trait,
/// as its tests mock the class).
pub trait ControllersMapInterface: Send + Sync {
    /// `getControllersMap()`.
    ///
    /// # Errors
    ///
    /// Upstream's exceptions, and those of the asset mapper, the UX
    /// package reader and Finder.
    fn get_controllers_map(&self) -> Result<ControllersMap>;

    /// `getControllersJsonPath()`.
    fn get_controllers_json_path(&self) -> Vec<u8>;

    /// `getControllerPaths()`.
    fn get_controller_paths(&self) -> Vec<Vec<u8>>;
}

/// `ControllersMapGenerator`.
#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
)]
pub struct ControllersMapGenerator {
    asset_mapper: Arc<dyn AssetMapperInterface>,
    ux_package_reader: UxPackageReader,
    controller_paths: Vec<Vec<u8>>,
    controllers_json_path: Vec<u8>,
    auto_import_locator: Option<Arc<dyn LocateAutoImport>>,
}

impl ControllersMapGenerator {
    /// `new ControllersMapGenerator($assetMapper, $uxPackageReader,
    /// $controllerPaths, $controllersJsonPath, $autoImportLocator)`.
    #[expect(
        clippy::disallowed_types,
        reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
    )]
    pub fn new(
        asset_mapper: Arc<dyn AssetMapperInterface>,
        ux_package_reader: UxPackageReader,
        controller_paths: Vec<Vec<u8>>,
        controllers_json_path: impl Into<Vec<u8>>,
        auto_import_locator: Option<Arc<dyn LocateAutoImport>>,
    ) -> Self {
        Self {
            asset_mapper,
            ux_package_reader,
            controller_paths,
            controllers_json_path: controllers_json_path.into(),
            auto_import_locator,
        }
    }

    fn load_custom_controllers(&self) -> Result<ControllersMap> {
        let mut finder = Finder::new();
        finder
            .r#in(symfony_finder::Args(self.controller_paths.clone()))?
            .files()
            .name(FILENAME_REGEX)
            // the filesystem iteration order is not stable, sort to keep the
            // generated controllers loader (and so its digest) deterministic
            .sort_by_name(false);

        let mut controllers_map = ControllersMap::new();
        for file in finder.get_iterator()? {
            let file = file?;
            let real_path = file.get_real_path().unwrap_or_default();
            // Skip .ts controller if .js version is available
            if file.get_extension() == b"ts" {
                let js = [&real_path[..real_path.len().saturating_sub(2)], b"js"].concat();
                if fs::file_exists(&js) {
                    continue;
                }
            }

            let name = controller_name(file.get_relative_pathname());

            let Some(asset) = self.asset_mapper.get_asset_from_source_path(&real_path)? else {
                return Err(Error::runtime(format!(
                    "Could not find an asset mapper path that points to the \"{}\" controller.",
                    String::from_utf8_lossy(&name)
                )));
            };

            let content = Filesystem::new().read_file(asset.source_path()?)?;
            let is_lazy = LAZY_FETCH
                .as_ref()
                .is_some_and(|re| re.is_match(&content).unwrap_or(false));

            insert(
                &mut controllers_map,
                name,
                MappedControllerAsset::new(asset, is_lazy, Vec::new()),
            );
        }

        Ok(controllers_map)
    }

    fn load_ux_controllers(&self) -> Result<ControllersMap> {
        if !fs::is_file(&self.controllers_json_path) {
            return Ok(ControllersMap::new());
        }

        let content = Filesystem::new().read_file(&self.controllers_json_path)?;
        let json_data = json::decode_assoc(&content, 512, false).map_err(|e| Error::Thrown {
            class: Class::Json,
            message: e.message().to_owned(),
        })?;

        let controllers_list = field(&json_data, "controllers")
            .and_then(as_array)
            .unwrap_or_default();

        let mut controllers_map = ControllersMap::new();
        for (package_name, package_controllers) in controllers_list.iter() {
            let package_name = package_name.bytes();
            let package_controllers = as_array(package_controllers).unwrap_or_default();
            for (controller_name, local_controller_config) in package_controllers.iter() {
                let package_metadata = self
                    .ux_package_reader
                    .read_package_metadata(&String::from_utf8_lossy(&package_name))?;
                if let Some((name, controller)) = self.ux_controller(
                    &package_name,
                    &controller_name.bytes(),
                    local_controller_config,
                    &package_metadata,
                )? {
                    insert(&mut controllers_map, name, controller);
                }
            }
        }

        Ok(controllers_map)
    }

    /// One controller of `controllers.json`, or `None` when it is not
    /// enabled.
    fn ux_controller(
        &self,
        package_name: &[u8],
        controller_name: &[u8],
        local_controller_config: &Value,
        package_metadata: &UxPackageMetadata,
    ) -> Result<Option<(Vec<u8>, MappedControllerAsset)>> {
        let controller_reference = [package_name, b"/", controller_name].concat();
        let package_controller_config = package_metadata
            .symfony_config
            .get(&Key::from("controllers"))
            .and_then(|c| field(c, &String::from_utf8_lossy(controller_name)))
            .filter(|c| !matches!(c, Value::Null));

        let Some(package_controller_config) = package_controller_config else {
            return Err(Error::runtime(format!(
                "Controller \"{}\" does not exist in the \"{}\" package.",
                String::from_utf8_lossy(&controller_reference),
                package_metadata.package_name
            )));
        };

        if !field(local_controller_config, "enabled").is_some_and(Value::is_truthy) {
            return Ok(None);
        }

        let package_directory = path::from_path(&package_metadata.package_directory);
        let main = field(package_controller_config, "main").map_or_else(Vec::new, text);
        let controller_main_path = [package_directory.as_slice(), b"/", &main].concat();
        let fetch_mode = field(local_controller_config, "fetch")
            .filter(|v| !matches!(v, Value::Null))
            .map_or_else(|| b"eager".to_vec(), text);
        let lazy = fetch_mode == b"lazy";

        let mut controller_normalized_name = str_replace(
            &controller_reference[1.min(controller_reference.len())..],
            &[(b"_".as_slice(), b"-".as_slice()), (b"/", b"--")],
        );

        for config in [package_controller_config, local_controller_config] {
            if let Some(name) = field(config, "name").filter(|v| !matches!(v, Value::Null)) {
                controller_normalized_name =
                    str_replace(&text(name), &[(b"/".as_slice(), b"--".as_slice())]);
            }
        }

        let Some(asset) = self
            .asset_mapper
            .get_asset_from_source_path(&controller_main_path)?
        else {
            return Err(Error::runtime(format!(
                "Could not find an asset mapper path that points to the \"{}\" controller in package \"{}\", defined in controllers.json.",
                String::from_utf8_lossy(controller_name),
                package_metadata.package_name
            )));
        };

        let auto_imports = field(local_controller_config, "autoimport")
            .and_then(as_array)
            .unwrap_or_default();
        let auto_imports = self.collect_auto_imports(&auto_imports, package_metadata)?;

        Ok(Some((
            controller_normalized_name,
            MappedControllerAsset::new(asset, lazy, auto_imports),
        )))
    }

    fn collect_auto_imports(
        &self,
        auto_imports: &PhpArray,
        current_package_metadata: &UxPackageMetadata,
    ) -> Result<Vec<super::mapped_controller_auto_import::MappedControllerAutoImport>> {
        let Some(auto_import_locator) = &self.auto_import_locator else {
            return Err(Error::Thrown {
                class: Class::InvalidArgument,
                message: "The \"autoImportLocator\" argument to \"Symfony\\UX\\StimulusBundle\\AssetMapper\\ControllersMapGenerator\" is required when using AssetMapper 6.4".to_owned(),
            });
        };

        let mut auto_import_items = Vec::new();
        for (path, enabled) in auto_imports.iter() {
            if !enabled.is_truthy() {
                continue;
            }

            auto_import_items.push(
                auto_import_locator.locate_auto_import(&path.bytes(), current_package_metadata)?,
            );
        }

        Ok(auto_import_items)
    }
}

impl ControllersMapInterface for ControllersMapGenerator {
    fn get_controllers_map(&self) -> Result<ControllersMap> {
        // array_merge(): a later name replaces the earlier one in place
        let mut map = self.load_ux_controllers()?;
        for (name, controller) in self.load_custom_controllers()? {
            insert(&mut map, name, controller);
        }
        Ok(map)
    }

    fn get_controllers_json_path(&self) -> Vec<u8> {
        self.controllers_json_path.clone()
    }

    fn get_controller_paths(&self) -> Vec<Vec<u8>> {
        self.controller_paths.clone()
    }
}

/// `$map[$name] = $controller`.
fn insert(map: &mut ControllersMap, name: Vec<u8>, controller: MappedControllerAsset) {
    if let Some(entry) = map.iter_mut().find(|(n, _)| *n == name) {
        entry.1 = controller;
    } else {
        map.push((name, controller));
    }
}

/// The controller name of a file's relative path name: the
/// `[-_]controller.[jt]s` suffix removed, `_` as `-` and directory
/// separators as `--`.
fn controller_name(relative_pathname: &[u8]) -> Vec<u8> {
    // use regex to extract 'controller'-postfix including extension
    let suffix = FILENAME
        .as_ref()
        .and_then(|re| re.captures_from(relative_pathname, 0).ok().flatten())
        .and_then(|groups| groups.get(1).copied().flatten())
        .map_or_else(Vec::new, |(start, end)| {
            relative_pathname[start..end].to_vec()
        });
    let name = str_replace(
        relative_pathname,
        &[
            (&[b"_".as_slice(), &suffix].concat(), b""),
            (&[b"-".as_slice(), &suffix].concat(), b""),
        ],
    );
    str_replace(&name, &[(b"_", b"-"), (b"/", b"--"), (b"\\", b"--")])
}

/// `str_replace($search, $replace, $subject)` with arrays: each pair in
/// turn, over the whole subject.
fn str_replace(subject: &[u8], pairs: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut subject = subject.to_vec();
    for (search, replace) in pairs {
        if search.is_empty() {
            continue;
        }
        let mut out = Vec::with_capacity(subject.len());
        let mut rest = subject.as_slice();
        while let Some(at) = rest.windows(search.len()).position(|w| w == *search) {
            out.extend_from_slice(&rest[..at]);
            out.extend_from_slice(replace);
            rest = &rest[at + search.len()..];
        }
        out.extend_from_slice(rest);
        subject = out;
    }
    subject
}

/// `$value[$key]` of an array.
fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Array(array) => array.get(&Key::from(key)),
        _ => None,
    }
}

fn as_array(value: &Value) -> Option<PhpArray> {
    match value {
        Value::Array(array) => Some(array.clone()),
        _ => None,
    }
}

/// `(string) $value`.
fn text(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}
