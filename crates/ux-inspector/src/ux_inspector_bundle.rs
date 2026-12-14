//! Port of `Symfony\UX\Inspector\UXInspectorBundle`: registers the
//! inspector, which only ever runs while `kernel.debug` is true.
//!
//! The "enabled" option can turn it off within debug, but never turn it
//! on outside it. When it resolves to false the response listener and the
//! route loader are kept as inert services and the controller is not
//! registered at all.
//!
//! The bundle's directory is `vendor://symfony/ux-inspector` (see
//! [`symfony_finder::embedded`]). PHP's `class_exists()` of the
//! `StimulusBundle`, `LiveComponentBundle` and `TurboBundle` classes is read
//! from the container's class registry (the classes PHP declared).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-inspector src/UXInspectorBundle.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_finder::embedded;
use symfony_http_kernel::bundle::AbstractBundle;

use crate::controller::inspector_controller::CLASS as INSPECTOR_CONTROLLER;
use crate::event_listener::inject_inspector_listener::CLASS as INJECT_INSPECTOR_LISTENER;
use crate::routing::inspector_route_loader::CLASS as INSPECTOR_ROUTE_LOADER;

/// `UXInspectorBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Inspector\\UXInspectorBundle";

/// The package's directory (`getPath()`: `\dirname(__DIR__)`), relative
/// to the embedded vendor directory.
pub const DIR: &str = "symfony/ux-inspector";

/// `$extensionAlias`.
const EXTENSION_ALIAS: &str = "ux_inspector";

/// `StimulusBundle::class`.
const STIMULUS_BUNDLE: &str = "Symfony\\UX\\StimulusBundle\\StimulusBundle";
/// `LiveComponentBundle::class`.
const LIVE_COMPONENT_BUNDLE: &str = "Symfony\\UX\\LiveComponent\\LiveComponentBundle";
/// `TurboBundle::class`.
const TURBO_BUNDLE: &str = "Symfony\\UX\\Turbo\\TurboBundle";

/// `final class UXInspectorBundle extends AbstractBundle`: the
/// subclass's methods; [`UxInspectorBundle::bundle`] is `new
/// UXInspectorBundle()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxInspectorBundle;

impl UxInspectorBundle {
    /// `new UXInspectorBundle()`, installed in the vendor directory.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        let dir = embedded::embed(DIR, b"");
        embedded::embed(&format!("{DIR}/src/UXInspectorBundle.php"), b"");
        embedded::embed(&format!("{DIR}/config/routes.php"), b"");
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

impl ConfigurableInterface for UxInspectorBundle {
    /// `configure($definition)`.
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        definition
            .root_node()
            .add_defaults_if_not_set()
            .children()
            .boolean_node("enabled")?
            .default_true()?
            .info("Enable the inspector. It stays off when kernel.debug is false.")
            .end()
            .boolean_node("pull_tab")?
            .default_true()?
            .info("Display a small pull tab on the right edge of the screen to open the Inspector.")
            .end()
            .array_node("exclude_paths", None)?
            .info("URL path prefixes where the inspector will not be injected")
            .scalar_prototype()?
            .end()
            .default_value(Value::Array(PhpArray::list([
                Value::from("/_profiler"),
                Value::from("/_wdt"),
                Value::from("/_error"),
                Value::from("/_fragment"),
            ])))?
            .end()
            .array_node("ignore_selectors", None)?
            .info("CSS selectors for DOM elements to skip during component detection")
            .scalar_prototype()?
            .end()
            .default_value(Value::Array(PhpArray::new()))?
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXInspectorBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for UxInspectorBundle {
    /// `prependExtension()`: the bundle does not override it, so it does
    /// nothing.
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> DiResult<()> {
        Ok(())
    }

    /// `loadExtension($config, $container, $builder)`.
    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        let (debug, class_exists) = {
            let builder = lock(container);
            let debug = if builder.has_parameter("kernel.debug") {
                builder.get_parameter("kernel.debug")?.is_truthy()
            } else {
                false
            };
            let registry = builder.class_registry();
            drop(builder);
            let class_exists = |class: &str| registry.class(class).is_some();
            (
                debug,
                [
                    class_exists(STIMULUS_BUNDLE),
                    class_exists(LIVE_COMPONENT_BUNDLE),
                    class_exists(TURBO_BUNDLE),
                ],
            )
        };
        let enabled = get(config, "enabled").is_truthy() && debug;

        let inspector_config = php_array![
            "pull_tab" => get(config, "pull_tab"),
            "ignore_selectors" => get(config, "ignore_selectors"),
            "packages" => php_array![
                "stimulus" => class_exists[0],
                "livecomponent" => class_exists[1],
                "turbo" => class_exists[2],
            ],
        ];

        let exclude_paths = get(config, "exclude_paths");

        configurator
            .services()?
            .set(Some(INSPECTOR_ROUTE_LOADER), None)?
            .arg("$enabled", enabled)?
            .tag("routing.route_loader", PhpArray::new())?;

        if enabled {
            configurator
                .services()?
                .set(Some(INSPECTOR_CONTROLLER), None)?
                .tag("controller.service_arguments", PhpArray::new())?;
        }

        configurator
            .services()?
            .set(Some(INJECT_INSPECTOR_LISTENER), None)?
            .arg("$enabled", enabled)?
            .arg("$config", Value::Array(inspector_config))?
            .arg("$excludePaths", exclude_paths)?
            .arg("$urlGenerator", service("router"))?
            .tag(
                "kernel.event_listener",
                php_array!["event" => "kernel.response", "priority" => -128],
            )?;

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        Vec::new()
    }
}

impl AbstractBundleSubclass for UxInspectorBundle {}
