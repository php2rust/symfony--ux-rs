//! Port of `Symfony\UX\StimulusBundle\DependencyInjection\StimulusExtension`.
//!
//! The `stimulus` extension: loads `config/services.php`, gives the
//! controllers map generator its paths, and prepends the bundle's
//! `assets/dist` to the `AssetMapper` paths when `AssetMapper` is there.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` and
//! `class_exists(ImportMapConfigReader::class)` are true: this crate
//! depends on symfony-asset-mapper.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/stimulus-bundle src/DependencyInjection/StimulusExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "file locators are shared (Arc), as the loader stores them"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::loader::LoaderInterface;
use symfony_config::{ConfigurationInterface, Error as ConfigError, FileLocator};
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_finder::fs;

use crate::config::{CONFIG_DIR, php_files};

/// `StimulusExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\StimulusBundle\\DependencyInjection\\StimulusExtension";

/// `AssetMapperInterface::class`.
const ASSET_MAPPER_INTERFACE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperInterface";

/// `__DIR__.'/../../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `final class StimulusExtension extends Extension implements
/// PrependExtensionInterface, ConfigurationInterface`.
#[derive(Debug)]
pub struct StimulusExtension {
    base: Extension,
}

impl Default for StimulusExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl StimulusExtension {
    /// `new StimulusExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `load($configs, $container)`.
    fn load_shared(&self, configs: &[PhpArray], shared: &SharedContainer) -> Result<()> {
        let dir = format!("vendor://{CONFIG_DIR}");
        let loader = PhpFileLoader::new(
            shared.clone(),
            Arc::new(FileLocator::new([dir.as_bytes()])),
            None,
            false,
        );
        for (path, php) in php_files() {
            loader.register(&path, php);
        }
        loader
            .load(&Value::from("services.php"), None)
            .map_err(|e| from_config_error(&e))?;

        let config = self.base.process_configuration(self, configs)?;

        let container = lock(shared);
        container
            .find_definition("stimulus.asset_mapper.controllers_map_generator")?
            .replace_argument(2, get(&config, "controller_paths"))?
            .replace_argument(3, get(&config, "controllers_json"))?;
        drop(container);

        // class_exists(ImportMapConfigReader::class): the auto import
        // locator stays.
        Ok(())
    }

    /// `isAssetMapperAvailable($container)`.
    fn is_asset_mapper_available(container: &ContainerBuilder) -> Result<bool> {
        // interface_exists(AssetMapperInterface::class): a class the
        // container's autoloader knows.
        if container
            .class_registry()
            .class(ASSET_MAPPER_INTERFACE)
            .is_none()
        {
            return Ok(false);
        }

        // Before Symfony 8.2, FrameworkBundle provided the AssetMapper configuration.
        let bundles_metadata = container.get_parameter("kernel.bundles_metadata")?;
        let Some(framework_bundle) = isset(&bundles_metadata, "FrameworkBundle") else {
            return Ok(false);
        };

        if isset(&bundles_metadata, "AssetMapperBundle").is_some() {
            return Ok(true);
        }
        let path = isset(&framework_bundle, "path")
            .and_then(|path| path.to_php_string())
            .unwrap_or_default();
        let file = format!(
            "{}/Resources/config/asset_mapper.php",
            path.to_string_lossy()
        );
        // is_file(), which sees the embedded vendor:// files
        Ok(fs::is_file(file.as_bytes()))
    }
}

/// `$array[$key]`, `null` when it is not set.
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `isset($value[$key])`: the entry when `value` is an array that has a
/// non-null one.
fn isset(value: &Value, key: &str) -> Option<Value> {
    value
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .filter(|v| !v.is_null())
        .cloned()
}

impl PrependExtensionInterface for StimulusExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        container.prepend_extension_config(
            "framework",
            php_array![
                "asset_mapper" => php_array![
                    "paths" => php_array![ASSETS_DIST => "@symfony/stimulus-bundle"],
                    "excluded_patterns" => php_array!["*.d.ts", "*/controllers.json"],
                ],
            ],
        );
        Ok(())
    }
}

impl ConfigurationInterface for StimulusExtension {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, ConfigError> {
        let tree_builder = TreeBuilder::new("stimulus")?;
        let root_node = tree_builder.get_root_node();

        root_node
            .children()
            .array_node("controller_paths", None)?
            .default_value(Value::Array(php_array![
                "%kernel.project_dir%/assets/controllers"
            ]))?
            .scalar_prototype()?
            .end()
            .end()
            .scalar_node("controllers_json")?
            .default_value(Value::from("%kernel.project_dir%/assets/controllers.json"))?
            .end()
            .end();

        Ok(tree_builder)
    }
}

impl ExtensionInterface for StimulusExtension {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: `stimulus`, by the naming convention.
    fn get_alias(&self) -> String {
        "stimulus".to_owned()
    }

    fn prepend(&self, container: &mut ContainerBuilder) -> Option<Result<()>> {
        Some(PrependExtensionInterface::prepend(self, container))
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[PhpArray],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(CLASS.to_owned())
    }

    /// `getConfiguration($config, $container)`: `$this`. The extension
    /// keeps no configuration state, so a new one is the same tree.
    fn get_configuration(
        &self,
        _config: &[PhpArray],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(Self::new()))
    }
}
