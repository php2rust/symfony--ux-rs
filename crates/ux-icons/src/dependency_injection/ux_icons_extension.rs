//! Port of `Symfony\UX\Icons\DependencyInjection\UXIconsExtension`.
//!
//! The `ux_icons` extension loads the service files and configures the
//! registries, the renderer and Iconify; it is its own configuration
//! (the `ux_icons` tree). http-kernel's `ConfigurableExtension` is its
//! `load()`: `loadInternal()` with the processed configuration.
//!
//! symfony-rs's config has `ArrayNodeDefinition::stringPrototype()`, so
//! `aliases` is a string prototype. `class_exists(PreAssetsCompileEvent::class)`
//! is the feature `asset-mapper`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/DependencyInjection/UXIconsExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "file locators are shared (Arc), as the loader stores them"
)]

use std::cmp::Reverse;
use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::loader::LoaderInterface;
use symfony_config::{ConfigurationInterface, Error as ConfigError, FileLocator};
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::config::{CONFIG_DIR, php_files};

/// `UXIconsExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Icons\\DependencyInjection\\UXIconsExtension";

/// `IconFinderInterface::class`.
const ICON_FINDER_INTERFACE: &str = "Symfony\\UX\\Icons\\IconFinderInterface";

/// `Iconify::API_ENDPOINT`.
const ICONIFY_API_ENDPOINT: &str = "https://api.iconify.design";

/// `final class UXIconsExtension extends ConfigurableExtension implements
/// ConfigurationInterface`.
#[derive(Debug)]
pub struct UXIconsExtension {
    base: Extension,
}

impl Default for UXIconsExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl UXIconsExtension {
    /// `new UXIconsExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `ConfigurableExtension::load()` on the shared container.
    fn load_shared(&self, configs: &[Value], shared: &SharedContainer) -> Result<()> {
        let merged_config = self.base.process_configuration(self, configs)?;
        load_internal(&merged_config, shared)
    }
}

/// `loadInternal($mergedConfig, $container)`.
fn load_internal(merged_config: &PhpArray, shared: &SharedContainer) -> Result<()> {
    load_service_file(shared, "services.php")?;

    let bundles = lock(shared).get_parameter("kernel.bundles")?;
    if bundles
        .as_array()
        .and_then(|bundles| bundles.get(&Key::from("TwigComponentBundle")))
        .is_some_and(|bundle| !bundle.is_null())
    {
        load_service_file(shared, "twig_component.php")?;
    }

    // class_exists(PreAssetsCompileEvent::class)
    #[cfg(feature = "asset-mapper")]
    load_service_file(shared, "asset_mapper.php")?;

    let mut icon_set_aliases = PhpArray::new();
    let mut icon_set_attributes = PhpArray::new();
    let mut icon_set_paths = PhpArray::new();
    let mut icon_suffix_attributes = PhpArray::new();
    for (prefix, config) in array(&get(merged_config, "icon_sets")).iter() {
        let config = array(config);
        if let Some(icon_attributes) = isset(&config, "icon_attributes") {
            icon_set_attributes.insert(prefix.clone(), icon_attributes);
        }
        if let Some(alias) = isset(&config, "alias") {
            icon_set_aliases.insert(prefix.clone(), alias);
        }
        if let Some(path) = isset(&config, "path") {
            icon_set_paths.insert(prefix.clone(), path);
        }
        if let Some(suffixes) = isset(&config, "suffixes") {
            let mut suffixes: Vec<(Key, Value)> = array(&suffixes)
                .iter()
                .map(|(suffix, s)| {
                    let attributes = isset(&array(s), "icon_attributes")
                        .unwrap_or_else(|| Value::Array(PhpArray::new()));
                    (suffix.clone(), attributes)
                })
                .collect();
            // uksort(..., fn ($a, $b) => \strlen($b) <=> \strlen($a))
            suffixes.sort_by_key(|(suffix, _)| Reverse(suffix.bytes().len()));
            let mut sorted = PhpArray::new();
            for (suffix, attributes) in suffixes {
                sorted.insert(suffix, attributes);
            }
            icon_suffix_attributes.insert(prefix.clone(), Value::Array(sorted));
        }
    }

    let mut container = lock(shared);
    container
        .register_for_autoconfiguration(ICON_FINDER_INTERFACE)
        .add_tag("ux_icons.finder", PhpArray::new());

    container
        .get_definition(".ux_icons.local_svg_icon_registry")?
        .set_argument(1, get(merged_config, "icon_dir"))
        .set_argument(2, Value::Array(icon_set_paths));

    container
        .get_definition(".ux_icons.template_icon_finder")?
        .set_argument(1, get(merged_config, "icon_dir"));

    container
        .get_definition(".ux_icons.icon_renderer")?
        .set_argument(1, get(merged_config, "default_icon_attributes"))
        .set_argument(2, get(merged_config, "aliases"))
        .set_argument(3, Value::Array(icon_set_attributes))
        .set_argument(4, Value::Array(icon_suffix_attributes));

    container
        .get_definition(".ux_icons.twig_icon_runtime")?
        .set_argument(1, get(merged_config, "ignore_not_found"));

    let iconify = array(&get(merged_config, "iconify"));
    container
        .get_definition(".ux_icons.iconify")?
        .set_argument(2, get(&iconify, "endpoint"));

    container
        .get_definition(".ux_icons.iconify_on_demand_registry")?
        .set_argument(1, Value::Array(icon_set_aliases.clone()));

    container
        .get_definition(".ux_icons.command.lock")?
        .set_argument(3, get(merged_config, "aliases"))
        .set_argument(4, Value::Array(icon_set_aliases));

    if !get(&iconify, "on_demand").is_truthy() || !get(&iconify, "enabled").is_truthy() {
        container.remove_definition(".ux_icons.iconify_on_demand_registry");
        container.remove_definition(".ux_icons.auto_lock_icon_registry");
    } else if get(&iconify, "auto_lock").is_truthy() {
        container
            .get_definition(".ux_icons.iconify_on_demand_registry")?
            .clear_tag("ux_icons.registry");
        container
            .get_definition(".ux_icons.auto_lock_icon_registry")?
            .add_tag("ux_icons.registry", php_array!["priority" => -10]);
    } else {
        container.remove_definition(".ux_icons.auto_lock_icon_registry");
    }

    drop(container);
    Ok(())
}

/// `$array[$key]`, `null` when the key is missing.
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `isset($array[$key])`: the value when it is set and not `null`.
fn isset(array: &PhpArray, key: &str) -> Option<Value> {
    array.get(&Key::from(key)).filter(|v| !v.is_null()).cloned()
}

/// The array a value holds; an empty one for any other value.
fn array(value: &Value) -> PhpArray {
    value.as_array().cloned().unwrap_or_default()
}

/// `$loader->load($file)` with a `PhpFileLoader` on `config/`.
fn load_service_file(shared: &SharedContainer, file: &str) -> Result<()> {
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
        .load(&Value::from(file), None)
        .map(|_| ())
        .map_err(|e| from_config_error(&e))
}

impl ConfigurationInterface for UXIconsExtension {
    /// `getConfigTreeBuilder()`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, ConfigError> {
        let builder = TreeBuilder::new("ux_icons")?;
        let root_node = builder.get_root_node();

        let children = root_node.children();
        children
            .scalar_node("icon_dir")?
            .info("The local directory where icons are stored.")
            .default_value(Value::from("%kernel.project_dir%/assets/icons"))?
            .end();
        children
            .array_node("default_icon_attributes", None)?
            .info("Default attributes to add to all icons.")
            .default_value(Value::Array(php_array!["fill" => "currentColor"]))?
            .example(php_array!["class" => "icon"])?
            .normalize_keys(false)
            .use_attribute_as_key("key", true)
            .scalar_prototype()?
            .cannot_be_empty()?
            .end()
            .end();

        let icon_set = children
            .array_node("icon_sets", None)?
            .info("Icon sets configuration.")
            .default_value(Value::Array(PhpArray::new()))?
            .normalize_keys(false)
            .use_attribute_as_key("prefix", true)
            .array_prototype()?
            .info("the icon set prefix (e.g. \"acme\")");
        let set_children = icon_set.children();
        set_children
            .scalar_node("path")?
            .info("The local icon set directory path.\n(cannot be used with 'alias')")
            .example("%kernel.project_dir%/assets/svg/acme")?
            .end();
        set_children
            .scalar_node("alias")?
            .info("The remote icon set identifier.\n(cannot be used with 'path')")
            .example("simple-icons")?
            .end();
        set_children
            .array_node("icon_attributes", None)?
            .info("Override default icon attributes for icons in this set.")
            .example(php_array!["class" => "icon icon-acme", "fill" => "none"])?
            .normalize_keys(false)
            .use_attribute_as_key("key", true)
            .scalar_prototype()?
            .cannot_be_empty()?
            .end()
            .end();
        set_children
            .array_node("suffixes", None)?
            .info("Suffix-based attributes (following Iconify naming conventions).\nhttps://iconify.design/docs/libraries/tools/icon-set/themes.html")
            .normalize_keys(false)
            .use_attribute_as_key("suffix", true)
            .array_prototype()?
            .info("The suffix name (e.g. \"solid\", \"20-solid\")")
            .children()
            .array_node("icon_attributes", None)?
            .info("Attributes for icons matching this suffix.")
            .normalize_keys(false)
            .use_attribute_as_key("key", true)
            .scalar_prototype()?
            .cannot_be_empty()?
            .end()
            .end()
            .end()
            .end()
            .end();
        set_children
            .end()
            .end()
            .validate()
            .if_true_with(|v: &Value| {
                v.as_array()
                    .is_some_and(|v| isset(v, "path").is_some() && isset(v, "alias").is_some())
            })
            .then_invalid("You cannot define both \"path\" and \"alias\" for an icon set.")
            .end()?
            .end();

        children
            .array_node("aliases", None)?
            .info("Icon aliases (map of alias => full name).")
            .example(php_array![
                "dots" => "clarity:ellipsis-horizontal-line",
                "privacy" => "bi:cookie",
            ])?
            .normalize_keys(false)
            .use_attribute_as_key("key", true)
            .string_prototype()?
            .cannot_be_empty()?
            .end()
            .end();
        children
            .array_node("iconify", None)?
            .info("Configuration for the remote icon service.")
            .can_be_disabled(None)?
            .children()
            .boolean_node("on_demand")?
            .info("Whether to download icons \"on demand\".")
            .default_true()?
            .end()
            .boolean_node("auto_lock")?
            .info("Persist \"on demand\" icons to the local icon directory (see \"icon_dir\").\nRecommended in dev only. Requires \"on_demand\" to be enabled.")
            .default_false()?
            .end()
            .scalar_node("endpoint")?
            .info("The endpoint for the Iconify icons API.")
            .default_value(Value::from(ICONIFY_API_ENDPOINT))?
            .cannot_be_empty()?
            .end()
            .end()
            .end();
        children
            .boolean_node("ignore_not_found")?
            .info("Ignore error when an icon is not found.\nSet to 'true' to fail silently.")
            .default_false()?
            .end();
        children.end();

        Ok(builder)
    }
}

impl ExtensionInterface for UXIconsExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: `ux_icons`, by the naming convention.
    fn get_alias(&self) -> String {
        "ux_icons".to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[Value],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(CLASS.to_owned())
    }

    /// `getConfiguration($config, $container)`: `$this`. The extension
    /// keeps no configuration state, so a new one is the same tree.
    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(Self::new()))
    }
}
