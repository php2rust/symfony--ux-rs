//! Port of `Symfony\UX\Router\UXRouterBundle`: a bundle that is its own
//! configurable extension (`ux_router`).
//!
//! The bundle's directory is `vendor://symfony/ux-router` (see
//! [`symfony_finder::embedded`]), so `loadExtension()` imports
//! `config/services.php` as upstream does.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is true: the
//! port is used with symfony-asset-mapper, as stimulus-bundle depends on
//! it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router src/UXRouterBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the configuration's subject is shared (Arc), as Configuration stores it"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{
    ConfigurableInterface, Configuration, DefinitionConfigurator, Processor,
};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{AbstractBundle, AbstractBundleSubclass};
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::loader::{
    IgnoreErrors, PhpFile, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{ContainerBuilder, Result as DiResult};
use symfony_finder::{embedded, fs};

use crate::config::{SERVICES_PHP, services_php};
use crate::event_listener::refresh_routes_listener::CLASS as REFRESH_ROUTES_LISTENER;

/// `UXRouterBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Router\\UXRouterBundle";

/// The package's directory (`dirname(__DIR__)`), relative to the
/// embedded vendor directory.
pub const DIR: &str = "symfony/ux-router";

/// `__DIR__.'/../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `$extensionAlias`.
const EXTENSION_ALIAS: &str = "ux_router";

/// `KernelEvents::REQUEST`.
const KERNEL_REQUEST: &str = "kernel.request";

/// `class UXRouterBundle extends AbstractBundle` (`@final`): the
/// subclass's methods; [`UxRouterBundle::bundle`] is `new
/// UXRouterBundle()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxRouterBundle;

impl UxRouterBundle {
    /// `new UXRouterBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        let dir = embedded::embed(DIR, b"");
        embedded::embed(&format!("{DIR}/src/UXRouterBundle.php"), b"");
        // getPath(): \dirname(__DIR__)
        AbstractBundle::new(CLASS, Self)
            .with_path(dir)
            .with_extension_alias(EXTENSION_ALIAS)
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

/// `isAssetMapperAvailable($builder)`.
fn is_asset_mapper_available(builder: &ContainerBuilder) -> DiResult<bool> {
    // Before Symfony 8.2, FrameworkBundle provided the AssetMapper configuration.
    let bundles_metadata = builder.get_parameter("kernel.bundles_metadata")?;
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

impl ConfigurableInterface for UxRouterBundle {
    /// `configure($definition)`.
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        definition
            .root_node()
            .children()
            .scalar_node("dump_directory")?
            .info("The directory where routes and TypeScript types are dumped.")
            .default_value(Value::from("%kernel.project_dir%/var/routes"))?
            .end()
            .boolean_node("dump_typescript")?
            .info("Control whether TypeScript types are dumped alongside routes. Disable this if you do not use TypeScript (e.g. in production when using AssetMapper).")
            .default_true()?
            .end()
            .array_node("routes", None)?
            .info("Route name patterns to expose to JavaScript. Prefix with a `!` to exclude a pattern. Supports wildcards (e.g., `app_*`, `!app_admin_*`). The `expose` route option takes precedence over patterns.")
            .scalar_prototype()?
            .end()
            .before_normalization()
            .if_string()
            .then(|v| Ok(Value::Array(PhpArray::list([v]))))
            .end()?
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXRouterBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for UxRouterBundle {
    /// `prependExtension($container, $builder)`.
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        let mut builder = lock(container);
        if !is_asset_mapper_available(&builder)? {
            return Ok(());
        }

        let configuration = Configuration::new(Arc::new(*self), None, EXTENSION_ALIAS);
        let configs = PhpArray::list(builder.get_extension_config(EXTENSION_ALIAS));
        let config = Processor::new()
            .process_configuration(&configuration, &configs)
            .map_err(|e| from_config_error(&e))?;

        let mut paths = php_array![ASSETS_DIST => "@symfony/ux-router"];
        let dump_directory = get(&config, "dump_directory")
            .to_php_string()
            .unwrap_or_default();
        paths.insert(
            Key::from_bytes(dump_directory.as_bytes()),
            Value::from("var/routes"),
        );
        builder.prepend_extension_config(
            "framework",
            php_array!["asset_mapper" => php_array!["paths" => paths]],
        );
        drop(builder);
        Ok(())
    }

    /// `loadExtension($config, $container, $builder)`.
    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        configurator.import(
            "../config/services.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )?;

        configurator
            .services()?
            .get("ux.router.cache_warmer.routes_cache_warmer")?
            .arg(2, get(config, "dump_directory"))?
            .arg(3, get(config, "dump_typescript"))?
            .arg(4, get(config, "routes"))?;

        configurator
            .services()?
            .get("ux.router.cache_warmer.dump_directory_cache_warmer")?
            .arg(1, get(config, "dump_directory"))?;

        let debug = lock(container).get_parameter("kernel.debug")?;
        if debug.is_truthy() {
            configurator
                .services()?
                .set(
                    Some("ux.router.event_listener.refresh_routes"),
                    Some(REFRESH_ROUTES_LISTENER),
                )?
                .args(php_array![
                    service("router"),
                    service("ux.router.routes_dumper"),
                    service("config_cache_factory"),
                    "%kernel.cache_dir%",
                    get(config, "dump_directory"),
                    get(config, "dump_typescript"),
                    get(config, "routes"),
                    "%kernel.default_locale%",
                ])?
                // After the AssetMapper dev server (35), which serves assets on its own, and before the router (32)
                .tag(
                    "kernel.event_listener",
                    php_array!["event" => KERNEL_REQUEST, "priority" => 33],
                )?;
        }

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        vec![(format!("vendor://{SERVICES_PHP}"), services_php())]
    }
}

impl AbstractBundleSubclass for UxRouterBundle {}
