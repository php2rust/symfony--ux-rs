//! Port of `Symfony\UX\React\DependencyInjection\ReactExtension`.
//!
//! `load()` defines the `twig.extension.react` service and the two
//! `AssetMapper` compilers; `prepend()` adds the package's `assets/dist`
//! to the `AssetMapper` paths when `AssetMapper` is there. The extension
//! is its own configuration (`react.controllers_path`,
//! `react.name_glob`).
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is true: the
//! port is used with symfony-asset-mapper, as stimulus-bundle depends on
//! it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-react src/DependencyInjection/ReactExtension.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::{ConfigurationInterface, Error as ConfigError};
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_finder::fs;

use crate::asset_mapper::{
    react_controller_loader_asset_compiler, react_replace_process_env_asset_compiler,
};
use crate::twig::react_component_extension;

/// `ReactExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\React\\DependencyInjection\\ReactExtension";

/// `__DIR__.'/../../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `class ReactExtension extends Extension implements
/// PrependExtensionInterface, ConfigurationInterface`.
#[derive(Debug)]
pub struct ReactExtension {
    base: Extension,
}

impl Default for ReactExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl ReactExtension {
    /// `new ReactExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `isAssetMapperAvailable($container)`.
    fn is_asset_mapper_available(container: &ContainerBuilder) -> Result<bool> {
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

impl PrependExtensionInterface for ReactExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        container.prepend_extension_config(
            "framework",
            php_array![
                "asset_mapper" => php_array![
                    "paths" => php_array![ASSETS_DIST => "@symfony/ux-react"],
                ],
            ],
        );
        Ok(())
    }
}

impl ConfigurationInterface for ReactExtension {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, ConfigError> {
        let tree_builder = TreeBuilder::new("react")?;
        let root_node = tree_builder.get_root_node();

        root_node
            .children()
            .scalar_node("controllers_path")?
            .info("The path to the directory where React controller components are stored - relevant only when using symfony/asset-mapper.")
            .default_value(Value::from("%kernel.project_dir%/assets/react/controllers"))?
            .end()
            .array_node("name_glob", None)?
            .info("The glob patterns to use to find React controller components inside of controllers_path")
            // find .js or .jsx files (.jsx files could be compiled to .js by a different compiler).
            .default_value(Value::Array(php_array!["*.js", "*.jsx"]))?
            .scalar_prototype()?
            .end()
            .end()
            .end();

        Ok(tree_builder)
    }
}

impl ExtensionInterface for ReactExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        let config = self.base.process_configuration(self, configs)?;

        container
            .set_definition(
                "twig.extension.react",
                Definition::new(Some(react_component_extension::CLASS), PhpArray::new()),
            )?
            .set_argument(0, Value::from(Reference::new("stimulus.helper")))
            .add_tag("twig.extension", PhpArray::new())
            .set_public(false);

        container
            .set_definition(
                "react.asset_mapper.react_controller_loader_compiler",
                Definition::new(
                    Some(react_controller_loader_asset_compiler::CLASS),
                    PhpArray::new(),
                ),
            )?
            .set_arguments(php_array![
                get(&config, "controllers_path"),
                get(&config, "name_glob"),
            ])
            // run before the core JavaScript compiler
            .add_tag("asset_mapper.compiler", php_array!["priority" => 100]);

        container
            .set_definition(
                "react.asset_mapper.replace_process_env_compiler",
                Definition::new(
                    Some(react_replace_process_env_asset_compiler::CLASS),
                    PhpArray::new(),
                ),
            )?
            .set_arguments(php_array!["%kernel.debug%"])
            .add_tag("asset_mapper.compiler", PhpArray::new());
        Ok(())
    }

    /// `getAlias()`: `react`, by the naming convention.
    fn get_alias(&self) -> String {
        "react".to_owned()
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
