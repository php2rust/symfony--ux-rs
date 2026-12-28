//! Port of `Symfony\UX\TwigComponent\DependencyInjection\TwigComponentExtension`.
//!
//! The `twig_component` extension registers the component services and
//! is its own configuration (the `twig_component` tree).
//!
//! symfony-rs's twig-bundle has `SafeClassPass`, so `class_exists(
//! SafeClassPass::class)` is true: `ComponentAttributes` gets the
//! `twig.safe_class` resource tag, and the `TwigEnvironmentConfigurator`
//! branch (for twig-bundle < 8.1) is not ported. The service files are
//! the ported ones ([`crate::config`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-twig-component src/DependencyInjection/TwigComponentExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "attribute configurators and file locators are shared (Arc), as the container stores them"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::loader::LoaderInterface;
use symfony_config::{Class, ConfigurationInterface, Error as ConfigError, FileLocator};
use symfony_dependency_injection::argument::{
    AbstractArgument, IteratorArgument, ServiceLocatorArgument,
};
use symfony_dependency_injection::class_metadata::AttributeMetadata;
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{
    ContainerBuilder, Error, InvalidBehavior, Parameter, Reference, Result,
};

use crate::attribute::as_twig_component::{AsTwigComponent, Template};
use crate::component_attributes;
use crate::config::{CONFIG_DIR, php_files};
use crate::twig::component_runtime;

/// `TwigComponentExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\DependencyInjection\\TwigComponentExtension";

/// `AsTwigComponent::class`.
const AS_TWIG_COMPONENT: &str = "Symfony\\UX\\TwigComponent\\Attribute\\AsTwigComponent";

/// `\sprintf('Added in %s.', TwigComponentPass::class)`.
const ADDED_IN_PASS: &str =
    "Added in Symfony\\UX\\TwigComponent\\DependencyInjection\\Compiler\\TwigComponentPass.";

/// `\sprintf('Added in %s.', ComponentListenerScopesPass::class)`.
const ADDED_IN_SCOPES_PASS: &str = "Added in Symfony\\UX\\TwigComponent\\DependencyInjection\\Compiler\\ComponentListenerScopesPass.";

/// `final class TwigComponentExtension extends Extension implements
/// ConfigurationInterface`.
#[derive(Debug)]
pub struct TwigComponentExtension {
    base: Extension,
}

impl Default for TwigComponentExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl TwigComponentExtension {
    /// `new TwigComponentExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `load()` on the shared container.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_shared(&self, configs: &[Value], shared: &SharedContainer) -> Result<()> {
        let mut container = lock(shared);
        let bundles = container.get_parameter("kernel.bundles")?;
        let twig_bundle = bundles
            .as_array()
            .and_then(|bundles| bundles.get(&Key::from("TwigBundle")));
        if twig_bundle.is_none_or(Value::is_null) {
            return Err(Error::logic(
                "The TwigBundle is not registered in your application. Try running \"composer require symfony/twig-bundle\".",
            ));
        }

        let config = self.base.process_configuration(self, configs)?;
        let defaults = get(&config, "defaults");
        container.set_parameter("ux.twig_component.component_defaults", defaults)?;
        let anonymous_template_directory = get(&config, "anonymous_template_directory");

        container
            .register(
                "ux.twig_component.component_template_finder",
                Some(COMPONENT_TEMPLATE_FINDER),
            )?
            .set_arguments(php_array![
                Reference::new("twig.loader"),
                anonymous_template_directory.clone(),
            ]);
        container.set_alias(
            COMPONENT_RENDERER_INTERFACE,
            "ux.twig_component.component_renderer",
        )?;

        container.register_attribute_for_autoconfiguration(
            AS_TWIG_COMPONENT,
            Arc::new(|definition, attribute, _reflector| {
                definition.add_tag("twig.component", as_twig_component(attribute).tag());
                Ok(())
            }),
        );

        container
            .register(
                "ux.twig_component.component_factory",
                Some(COMPONENT_FACTORY),
            )?
            .set_arguments(php_array![
                Reference::new("ux.twig_component.component_template_finder"),
                AbstractArgument::new(ADDED_IN_PASS),
                Reference::new("property_accessor"),
                Reference::new("event_dispatcher"),
                AbstractArgument::new(ADDED_IN_PASS),
                AbstractArgument::new(ADDED_IN_PASS),
                Reference::new("twig"),
                AbstractArgument::new(ADDED_IN_SCOPES_PASS),
            ])
            .add_tag("kernel.reset", php_array!["method" => "reset"]);

        container.register("ux.twig_component.component_stack", Some(COMPONENT_STACK))?;

        // Editing a private property does not rebuild the container, so cached metadata would go stale in debug mode
        let component_properties_cache = if container.get_parameter("kernel.debug")?.is_truthy() {
            Value::Null
        } else {
            Value::from(Reference::with_behavior(
                "cache.ux.twig_component",
                InvalidBehavior::Ignore,
            ))
        };

        container
            .register(
                "ux.twig_component.component_properties",
                Some(COMPONENT_PROPERTIES),
            )?
            .set_arguments(php_array![
                Reference::new("property_accessor"),
                AbstractArgument::new(ADDED_IN_PASS),
                component_properties_cache,
            ]);

        container
            .register(
                "ux.twig_component.component_renderer",
                Some(COMPONENT_RENDERER),
            )?
            .set_arguments(php_array![
                Reference::new("twig"),
                Reference::new("event_dispatcher"),
                Reference::new("ux.twig_component.component_factory"),
                Reference::new("ux.twig_component.component_properties"),
                Reference::new("ux.twig_component.component_stack"),
            ])
            .add_tag("kernel.reset", php_array!["method" => "reset"]);

        container
            .register(
                "ux.twig_component.twig.component_extension",
                Some(COMPONENT_EXTENSION),
            )?
            .add_tag("twig.extension", PhpArray::new());

        container
            .register(
                "ux.twig_component.twig.component_runtime",
                Some(COMPONENT_RUNTIME),
            )?
            .set_arguments(php_array![
                Reference::new("ux.twig_component.component_renderer"),
                ServiceLocatorArgument::from_tagged(IteratorArgument::tagged(
                    "ux.twig_component.twig_renderer",
                    Some("key"),
                    true,
                    Vec::new(),
                    false,
                )),
                Reference::new("ux.twig_component.component_stack"),
            ])
            .add_tag("twig.runtime", PhpArray::new());

        container
            .register("ux.twig_component.twig.lexer", Some(COMPONENT_LEXER))?
            .set_arguments(php_array![Reference::new("twig")]);

        // class_exists(SafeClassPass::class): symfony-rs's twig-bundle has it.
        container
            .register(component_attributes::CLASS, None)?
            .add_resource_tag("twig.safe_class", php_array!["strategy" => "html"]);

        container
            .register("ux.twig_component.command.debug", Some(DEBUG_COMMAND))?
            .set_arguments(php_array![
                Parameter::new("twig.default_path"),
                Reference::new("ux.twig_component.component_factory"),
                Reference::new("twig"),
                AbstractArgument::new(ADDED_IN_PASS),
                anonymous_template_directory,
            ])
            .add_tag("console.command", PhpArray::new());

        let profiler = get(&config, "profiler");
        let profiler = profiler.as_array().cloned().unwrap_or_default();
        let profiler_enabled = self.base.is_config_enabled(&container, &profiler)?;
        drop(container);

        if profiler_enabled {
            load_service_file(shared, "debug.php")?;

            lock(shared)
                .get_definition("ux.twig_component.data_collector")?
                .set_argument(2, get(&Value::Array(profiler), "collect_components"));
        }

        load_service_file(shared, "cache.php")?;

        lock(shared)
            .register("ux.twig_component.cache_warmer", Some(CACHE_WARMER))?
            .set_arguments(php_array![Reference::new(PSR_CONTAINER_INTERFACE)])
            .add_tag("kernel.cache_warmer", PhpArray::new())
            .add_tag(
                "container.service_subscriber",
                php_array!["id" => "ux.twig_component.component_properties"],
            );

        Ok(())
    }
}

/// `ComponentTemplateFinder::class`.
const COMPONENT_TEMPLATE_FINDER: &str = "Symfony\\UX\\TwigComponent\\ComponentTemplateFinder";
/// `ComponentRendererInterface::class`.
const COMPONENT_RENDERER_INTERFACE: &str = "Symfony\\UX\\TwigComponent\\ComponentRendererInterface";
/// `ComponentFactory::class`.
const COMPONENT_FACTORY: &str = "Symfony\\UX\\TwigComponent\\ComponentFactory";
/// `ComponentStack::class`.
const COMPONENT_STACK: &str = "Symfony\\UX\\TwigComponent\\ComponentStack";
/// `ComponentProperties::class`.
const COMPONENT_PROPERTIES: &str = "Symfony\\UX\\TwigComponent\\ComponentProperties";
/// `ComponentRenderer::class`.
const COMPONENT_RENDERER: &str = "Symfony\\UX\\TwigComponent\\ComponentRenderer";
/// `ComponentExtension::class`.
const COMPONENT_EXTENSION: &str = "Symfony\\UX\\TwigComponent\\Twig\\ComponentExtension";
/// `ComponentRuntime::class`.
const COMPONENT_RUNTIME: &str = component_runtime::CLASS;
/// `ComponentLexer::class`.
const COMPONENT_LEXER: &str = "Symfony\\UX\\TwigComponent\\Twig\\ComponentLexer";
/// `TwigComponentDebugCommand::class`.
const DEBUG_COMMAND: &str = "Symfony\\UX\\TwigComponent\\Command\\TwigComponentDebugCommand";
/// `TwigComponentCacheWarmer::class`.
const CACHE_WARMER: &str = "Symfony\\UX\\TwigComponent\\CacheWarmer\\TwigComponentCacheWarmer";
/// `\Psr\Container\ContainerInterface::class`.
const PSR_CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";

/// `$array[$key]`, `null` when the key is missing.
fn get(array: &impl AsArray, key: &str) -> Value {
    array
        .php_array()
        .and_then(|a| a.get(&Key::from(key)))
        .cloned()
        .unwrap_or(Value::Null)
}

/// A value that may hold a PHP array.
trait AsArray {
    /// The array, if any.
    fn php_array(&self) -> Option<&PhpArray>;
}

impl AsArray for PhpArray {
    fn php_array(&self) -> Option<&PhpArray> {
        Some(self)
    }
}

impl AsArray for Value {
    fn php_array(&self) -> Option<&PhpArray> {
        self.as_array()
    }
}

/// `new AsTwigComponent(...$arguments)` from the attribute's recorded
/// arguments (`$name`, `$template`, `$exposePublicProps`,
/// `$attributesVar`), by name or by position.
fn as_twig_component(attribute: &AttributeMetadata) -> AsTwigComponent {
    let argument = |position: i64, name: &str| {
        attribute
            .arguments
            .get(&Key::from(name))
            .or_else(|| attribute.arguments.get(&Key::Int(position)))
            .cloned()
    };
    let mut component = AsTwigComponent::default();
    if let Some(Value::String(name)) = argument(0, "name") {
        component.name = Some(name.to_string_lossy().into_owned());
    }
    if let Some(Value::String(template)) = argument(1, "template") {
        component.template = Template::Path(template.to_string_lossy().into_owned());
    }
    if let Some(expose) = argument(2, "exposePublicProps") {
        component.expose_public_props = expose.is_truthy();
    }
    if let Some(Value::String(attributes_var)) = argument(3, "attributesVar") {
        component.attributes_var = attributes_var.to_string_lossy().into_owned();
    }
    component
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

/// `validate()->always(...)` of `defaults`: each namespace must end in
/// a backslash.
fn validate_defaults(v: Value) -> Result<Value, ConfigError> {
    if let Some(defaults) = v.as_array() {
        for (namespace, _) in defaults.iter() {
            let namespace = String::from_utf8_lossy(&namespace.bytes()).into_owned();
            if !namespace.ends_with('\\') {
                return Err(ConfigError::new(
                    Class::InvalidConfiguration,
                    format!(
                        "The twig_component.defaults namespace \"{namespace}\" is invalid: it must end in a \"\\\"."
                    ),
                ));
            }
        }
    }
    Ok(v)
}

impl ConfigurationInterface for TwigComponentExtension {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, ConfigError> {
        let tree_builder = TreeBuilder::new("twig_component")?;
        let root_node = tree_builder.get_root_node();

        root_node
            .children()
            .array_node("defaults", None)?
            .is_required()?
            .use_attribute_as_key("namespace", true)
            .validate()
            .always_then(validate_defaults)
            .end()?
            .array_prototype()?
            .before_normalization()
            .if_string()
            .then(|v| Ok(Value::Array(php_array!["template_directory" => v])))
            .end()?
            .children()
            .scalar_node("template_directory")?
            .default_value(Value::from("components"))?
            .end()
            .scalar_node("name_prefix")?
            .default_value(Value::from(""))?
            .end()
            .end()
            .end()
            .end()
            .scalar_node("anonymous_template_directory")?
            .is_required()?
            .info("Defaults to `components`")
            .end()
            .array_node("profiler", None)?
            .info("Enables the profiler for Twig Component")
            .can_be_enabled(None)?
            .children()
            .boolean_node("enabled")?
            .default_value(Value::from("%kernel.debug%"))?
            .end()
            .boolean_node("collect_components")?
            .info("Collect components instances")
            .default_true()?
            .end()
            .end()
            .end()
            .end();

        Ok(tree_builder)
    }
}

impl ExtensionInterface for TwigComponentExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: `twig_component`, by the naming convention.
    fn get_alias(&self) -> String {
        "twig_component".to_owned()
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
