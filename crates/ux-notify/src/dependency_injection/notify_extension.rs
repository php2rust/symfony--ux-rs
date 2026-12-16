//! Port of `Symfony\UX\Notify\DependencyInjection\NotifyExtension`.
//!
//! `load()` (http-kernel's `ConfigurableExtension`: `loadInternal()` with
//! the processed configuration) registers the Twig extension and its
//! runtime on the configured Mercure hub; `prepend()` adds the package's
//! `assets/dist` to the `AssetMapper` paths when `AssetMapper` is there.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is a lookup in the
//! container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-notify src/DependencyInjection/NotifyExtension.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::ConfigurationInterface;
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_finder::fs;

use crate::dependency_injection::configuration::{CLASS as CONFIGURATION, Configuration};
use crate::twig::notify_extension::CLASS as TWIG_NOTIFY_EXTENSION;
use crate::twig::notify_runtime::CLASS as NOTIFY_RUNTIME;

/// `NotifyExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Notify\\DependencyInjection\\NotifyExtension";

/// `AssetMapperInterface::class`.
const ASSET_MAPPER_INTERFACE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperInterface";

/// `__DIR__.'/../../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `final class NotifyExtension extends ConfigurableExtension implements
/// PrependExtensionInterface`.
#[derive(Debug)]
pub struct NotifyExtension {
    base: Extension,
}

impl Default for NotifyExtension {
    fn default() -> Self {
        Self::new()
    }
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

impl NotifyExtension {
    /// `new NotifyExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `loadInternal($config, $container)`.
    fn load_internal(config: &PhpArray, container: &mut ContainerBuilder) -> Result<()> {
        container
            .register("notify.twig_extension", Some(TWIG_NOTIFY_EXTENSION))?
            .add_tag("twig.extension", PhpArray::new());

        let mercure_hub = config
            .get(&Key::from("mercure_hub"))
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |id| id.to_string_lossy().into_owned());
        container
            .register("notify.twig_runtime", Some(NOTIFY_RUNTIME))?
            .set_arguments(php_array![
                Value::from(Reference::new(mercure_hub)),
                Value::from(Reference::new("stimulus.helper")),
            ])
            .add_tag("twig.runtime", PhpArray::new());
        Ok(())
    }

    /// `isAssetMapperAvailable($container)`.
    fn is_asset_mapper_available(container: &ContainerBuilder) -> Result<bool> {
        // interface_exists(AssetMapperInterface::class)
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

impl PrependExtensionInterface for NotifyExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        container.prepend_extension_config(
            "framework",
            php_array![
                "asset_mapper" => php_array![
                    "paths" => php_array![ASSETS_DIST => "@symfony/ux-notify"],
                ],
            ],
        );
        Ok(())
    }
}

impl ExtensionInterface for NotifyExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `ConfigurableExtension::load($configs, $container)`.
    fn load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        let config = self.base.process_configuration(&Configuration, configs)?;
        Self::load_internal(&config, container)
    }

    /// `getAlias()`: `notify`, by the naming convention.
    fn get_alias(&self) -> String {
        "notify".to_owned()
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
        Some(CONFIGURATION.to_owned())
    }

    fn get_configuration(
        &self,
        _config: &[PhpArray],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(Configuration))
    }
}
