//! Port of `Symfony\UX\Turbo\DependencyInjection\TurboExtension`.
//!
//! `load()` loads `config/services.php`, gives the Twig runtime its
//! default transport and the Twig broadcaster its template prefixes,
//! autoconfigures the renderers and broadcasters, and removes the
//! broadcasting services when they are disabled. `prepend()` adds the
//! package's `assets/dist` to the `AssetMapper` paths when `AssetMapper`
//! is there.
//!
//! PHP's `class_exists()` checks: `TwigBundle` and `AssetMapperInterface`
//! are there (the port is used with symfony-twig-bundle and
//! symfony-asset-mapper, as stimulus-bundle depends on them);
//! `DoctrineBundle` and the ORM are what [`TurboExtension::new`] is told.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/DependencyInjection/TurboExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "file locators are shared (Arc), as the loader stores them"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::loader::LoaderInterface;
use symfony_config::{ConfigurationInterface, FileLocator};
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};
use symfony_finder::fs;

pub use crate::classes::TURBO_EXTENSION as CLASS;
use crate::classes::{BROADCASTER_INTERFACE, CONFIGURATION, TURBO_EXTENSION};

/// `AssetMapperInterface::class`.
const ASSET_MAPPER_INTERFACE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperInterface";
use crate::config::{CONFIG_DIR, php_files};
use crate::dependency_injection::compiler::register_mercure_hubs_pass::IGNORE_COOKIE_DOMAIN_ERRORS;
use crate::dependency_injection::configuration::Configuration;
use crate::stream_source_renderer_interface::CLASS as STREAM_SOURCE_RENDERER_INTERFACE;
use crate::twig::turbo_stream_listen_renderer_interface::CLASS as TURBO_STREAM_LISTEN_RENDERER_INTERFACE;

/// `__DIR__.'/../../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `InvalidConfigurationException::class`.
const INVALID_CONFIGURATION_EXCEPTION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

/// `final class TurboExtension extends Extension implements
/// PrependExtensionInterface`.
#[derive(Debug)]
pub struct TurboExtension {
    base: Extension,
    doctrine_installed: bool,
}

impl Default for TurboExtension {
    /// The extension, with `DoctrineBundle` and the ORM installed when the
    /// crate's `doctrine-orm` feature is on.
    fn default() -> Self {
        Self::new(cfg!(feature = "doctrine-orm"))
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

impl TurboExtension {
    /// `new TurboExtension()`, with `DoctrineBundle` and the ORM installed
    /// or not.
    #[must_use]
    pub fn new(doctrine_installed: bool) -> Self {
        Self {
            base: Extension::new(TURBO_EXTENSION),
            doctrine_installed,
        }
    }

    /// The extension's `Configuration`.
    const fn configuration(&self) -> Configuration {
        Configuration {
            doctrine_installed: self.doctrine_installed,
        }
    }

    /// `load($configs, $container)`.
    fn load_shared(&self, configs: &[Value], shared: &SharedContainer) -> Result<()> {
        let config = self
            .base
            .process_configuration(&self.configuration(), configs)?;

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

        let mut container = lock(shared);
        container
            .get_definition("turbo.twig.runtime")?
            .replace_argument(1, get(&config, "default_transport"))?;
        let ignore_cookie_domain_errors = get(&config, "mercure")
            .as_array()
            .map_or(Value::Null, |mercure| {
                get(mercure, "ignore_cookie_domain_errors")
            });
        container.set_parameter(IGNORE_COOKIE_DOMAIN_ERRORS, ignore_cookie_domain_errors)?;

        Self::register_twig(&config, &mut container)?;
        let result = self.register_broadcast(&config, &mut container);
        drop(container);
        result
    }

    /// `registerTwig($config, $container)`.
    fn register_twig(config: &PhpArray, container: &mut ContainerBuilder) -> Result<()> {
        let broadcast = get(config, "broadcast");
        container
            .get_definition("turbo.broadcaster.action_renderer")?
            .replace_argument(
                2,
                isset(&broadcast, "entity_template_prefixes").unwrap_or_default(),
            )?;

        container
            .register_for_autoconfiguration(TURBO_STREAM_LISTEN_RENDERER_INTERFACE)
            .add_tag("turbo.renderer.stream_listen", PhpArray::new());
        container
            .register_for_autoconfiguration(STREAM_SOURCE_RENDERER_INTERFACE)
            .add_tag("turbo.stream_source_renderer", PhpArray::new());
        Ok(())
    }

    /// `registerBroadcast($config, $container, $loader)`.
    fn register_broadcast(
        &self,
        config: &PhpArray,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        let broadcast = get(config, "broadcast");
        let enabled = isset(&broadcast, "enabled").is_some_and(|v| v.is_truthy());
        if !enabled {
            container.remove_definition("turbo.twig.extension");
            container.remove_definition("turbo.doctrine.event_listener");
            return Ok(());
        }

        container
            .register_for_autoconfiguration(BROADCASTER_INTERFACE)
            .add_tag("turbo.broadcaster", PhpArray::new());

        let doctrine_orm = isset(&broadcast, "doctrine_orm").unwrap_or_default();
        if !isset(&doctrine_orm, "enabled").is_some_and(|v| v.is_truthy()) {
            container.remove_definition("turbo.doctrine.event_listener");
            return Ok(());
        }

        if !self.doctrine_installed {
            return Err(Error::new(
                ErrorKind::Other(INVALID_CONFIGURATION_EXCEPTION.to_owned()),
                "You cannot use the Doctrine ORM integration as the Doctrine bundle is not installed. Try running \"composer require symfony/orm-pack\".",
            ));
        }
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

impl PrependExtensionInterface for TurboExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        container.prepend_extension_config(
            "framework",
            php_array![
                "asset_mapper" => php_array![
                    "paths" => php_array![ASSETS_DIST => "@symfony/ux-turbo"],
                    "importmap_script_attributes" => php_array![
                        "data-turbo-track" => "reload",
                    ],
                ],
            ],
        );
        Ok(())
    }
}

impl ExtensionInterface for TurboExtension {
    fn class(&self) -> &str {
        TURBO_EXTENSION
    }

    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: `turbo`, by the naming convention.
    fn get_alias(&self) -> String {
        "turbo".to_owned()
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
        Some(Box::new(self.configuration()))
    }
}
