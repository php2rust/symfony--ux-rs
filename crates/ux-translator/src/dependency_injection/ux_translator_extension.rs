//! Port of `Symfony\UX\Translator\DependencyInjection\UxTranslatorExtension`.
//!
//! `load()` loads `config/services.php` and gives the cache warmer its
//! configuration; `prepend()` adds the package's `assets/dist` and the
//! dump directory to the `AssetMapper` paths when `AssetMapper` is there.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is true: the
//! port is used with symfony-asset-mapper, as stimulus-bundle depends on
//! it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/DependencyInjection/UxTranslatorExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "file locators are shared (Arc), as the loader stores them"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::loader::LoaderInterface;
use symfony_config::{ConfigurationInterface, FileLocator, Processor};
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
use crate::dependency_injection::configuration::{CLASS as CONFIGURATION, Configuration};

/// `UxTranslatorExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Translator\\DependencyInjection\\UxTranslatorExtension";

/// `__DIR__.'/../../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `class UxTranslatorExtension extends Extension implements
/// PrependExtensionInterface`.
#[derive(Debug)]
pub struct UxTranslatorExtension {
    base: Extension,
}

impl Default for UxTranslatorExtension {
    fn default() -> Self {
        Self::new()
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

impl UxTranslatorExtension {
    /// `new UxTranslatorExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `load($configs, $container)`.
    fn load_shared(&self, configs: &[Value], shared: &SharedContainer) -> Result<()> {
        let config = self.base.process_configuration(&Configuration, configs)?;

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

        let mut included_domains = Value::Array(PhpArray::new());
        let mut excluded_domains = Value::Array(PhpArray::new());

        let domains = get(&config, "domains");
        if !domains.is_null() {
            let elements = isset(&domains, "elements").unwrap_or_default();
            let inclusive = isset(&domains, "type")
                .and_then(|t| t.to_php_string())
                .is_some_and(|t| t.as_bytes() == b"inclusive");
            if inclusive {
                included_domains = elements;
            } else {
                excluded_domains = elements;
            }
        }

        let keys_patterns = isset(&Value::Array(config.clone()), "keys_patterns")
            .unwrap_or_else(|| Value::Array(PhpArray::new()));

        let container = lock(shared);
        container
            .get_definition("ux.translator.cache_warmer.translations_cache_warmer")?
            .set_argument(2, get(&config, "dump_directory"))
            .set_argument(3, get(&config, "dump_typescript"))
            .set_argument(4, included_domains)
            .set_argument(5, excluded_domains)
            .set_argument(6, keys_patterns);
        container
            .get_definition("ux.translator.cache_warmer.dump_directory_cache_warmer")?
            .set_argument(1, get(&config, "dump_directory"));
        drop(container);
        Ok(())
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

impl PrependExtensionInterface for UxTranslatorExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        let configs = PhpArray::list(container.get_extension_config(&self.get_alias()));
        let config = Processor::new()
            .process_configuration(&Configuration, &configs)
            .map_err(|e| from_config_error(&e))?;

        let mut paths = php_array![ASSETS_DIST => "@symfony/ux-translator"];
        let dump_directory = get(&config, "dump_directory")
            .to_php_string()
            .unwrap_or_default();
        paths.insert(
            Key::from_bytes(dump_directory.as_bytes()),
            Value::from("var/translations"),
        );
        container.prepend_extension_config(
            "framework",
            php_array!["asset_mapper" => php_array!["paths" => paths]],
        );
        Ok(())
    }
}

impl ExtensionInterface for UxTranslatorExtension {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: `ux_translator`, by the naming convention.
    fn get_alias(&self) -> String {
        "ux_translator".to_owned()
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

    /// `getConfiguration()`: the `Configuration` class of the extension's
    /// namespace.
    fn get_configuration_class(
        &self,
        _config: &[Value],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(CONFIGURATION.to_owned())
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(Configuration))
    }
}
