//! Port of `Symfony\UX\LiveComponent\DependencyInjection\LiveComponentExtension`.
//!
//! The `live_component` extension registers the live component services
//! and is its own configuration (the `live_component` tree). Its
//! `prepend()` adds the form theme and the asset mapper path.
//!
//! symfony-rs has asset-mapper, so `interface_exists(
//! AssetMapperInterface::class)` is true. The bundle's
//! `assets/dist` directory is this crate's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/DependencyInjection/LiveComponentExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "attribute configurators are shared (Arc), as the container stores them"
)]

use std::sync::Arc;

use php_value::string::trim;
use php_value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::{ConfigurationInterface, Error as ConfigError};
use symfony_dependency_injection::argument::{AbstractArgument, IteratorArgument};
use symfony_dependency_injection::class_metadata::AttributeMetadata;
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, ErrorKind, InvalidBehavior, Parameter, Reference, Result,
};
use symfony_finder::fs;
use symfony_ux_twig_component::attribute::as_twig_component::Template;

use crate::attribute::as_live_component::{AsLiveComponent, AsLiveComponentArgs};
use crate::event_listener::defer_live_component_subscriber;
use crate::metadata::live_component_metadata_cache_warmer::LiveComponentMetadataCacheWarmer;

/// `LiveComponentExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\DependencyInjection\\LiveComponentExtension";

/// `LiveComponentExtension::TEMPLATES_MAP_FILENAME`.
pub const TEMPLATES_MAP_FILENAME: &str = "live_components_twig_templates.map";

/// `LiveComponentBundle::HYDRATION_EXTENSION_TAG`.
pub const HYDRATION_EXTENSION_TAG: &str = "live_component.hydration_extension";

/// `__DIR__.'/../../assets/dist'`.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

const NS: &str = "Symfony\\UX\\LiveComponent\\";
const AS_LIVE_COMPONENT: &str = "Symfony\\UX\\LiveComponent\\Attribute\\AsLiveComponent";
const HYDRATION_EXTENSION_INTERFACE: &str =
    "Symfony\\UX\\LiveComponent\\Hydration\\HydrationExtensionInterface";
/// `ComponentValidator::class`.
pub const COMPONENT_VALIDATOR: &str = "Symfony\\UX\\LiveComponent\\ComponentValidator";
const COMPONENT_VALIDATOR_INTERFACE: &str =
    "Symfony\\UX\\LiveComponent\\ComponentValidatorInterface";
const LIVE_RESPONDER: &str = "Symfony\\UX\\LiveComponent\\LiveResponder";
const LIVE_COMPONENT_HYDRATOR: &str = "Symfony\\UX\\LiveComponent\\LiveComponentHydrator";
const LIVE_COMPONENT_METADATA_FACTORY: &str =
    "Symfony\\UX\\LiveComponent\\Metadata\\LiveComponentMetadataFactory";
const DETERMINISTIC_TWIG_ID_CALCULATOR: &str =
    "Symfony\\UX\\LiveComponent\\Twig\\DeterministicTwigIdCalculator";
const CHILD_COMPONENT_PARTIAL_RENDERER: &str =
    "Symfony\\UX\\LiveComponent\\Util\\ChildComponentPartialRenderer";
const LIVE_CONTROLLER_ATTRIBUTES_CREATOR: &str =
    "Symfony\\UX\\LiveComponent\\Util\\LiveControllerAttributesCreator";
const COMPONENT_FACTORY: &str = "Symfony\\UX\\TwigComponent\\ComponentFactory";
const COMPONENT_RENDERER: &str = "Symfony\\UX\\TwigComponent\\ComponentRenderer";
const ROUTER_INTERFACE: &str = "Symfony\\Component\\Routing\\RouterInterface";
const TWIG_ENVIRONMENT: &str = "Twig\\Environment";
/// `\sprintf('Added in %s.', LiveComponentPass::class)`.
const ADDED_IN_PASS: &str =
    "Added in Symfony\\UX\\LiveComponent\\DependencyInjection\\Compiler\\LiveComponentPass.";

/// `final class LiveComponentExtension extends Extension implements
/// PrependExtensionInterface, ConfigurationInterface`.
#[derive(Debug)]
pub struct LiveComponentExtension {
    base: Extension,
}

impl Default for LiveComponentExtension {
    fn default() -> Self {
        Self::new()
    }
}

/// `['key' => $key, 'id' => $id]`, a `container.service_subscriber` tag.
fn subscriber(key: &str, id: &str) -> PhpArray {
    php_array!["key" => key, "id" => id]
}

/// `$array[$key]`, `null` when the key is missing.
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `isset($array[$key])` on a parameter value.
fn isset(value: &Value, key: &str) -> Option<Value> {
    value
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .filter(|v| !v.is_null())
        .cloned()
}

impl LiveComponentExtension {
    /// `new LiveComponentExtension()`.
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

    /// `load($configs, $container)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_container(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        container.register_attribute_for_autoconfiguration(
            AS_LIVE_COMPONENT,
            Arc::new(|definition, attribute, _reflector| {
                let mut tag = PhpArray::new();
                for (key, value) in as_live_component(attribute)?.service_config().iter() {
                    let empty = matches!(value, Value::String(s) if s.is_empty());
                    if !value.is_null() && !empty {
                        tag.insert(key.clone(), value.clone());
                    }
                }
                definition
                    .add_tag("twig.component", tag)
                    .add_tag("controller.service_arguments", PhpArray::new());
                Ok(())
            }),
        );

        let config = self.base.process_configuration(self, configs)?;
        let secret = get(&config, "secret");

        container
            .register_for_autoconfiguration(HYDRATION_EXTENSION_INTERFACE)
            .add_tag(HYDRATION_EXTENSION_TAG, PhpArray::new());

        container
            .register(
                "ux.live_component.component_hydrator",
                Some(LIVE_COMPONENT_HYDRATOR),
            )?
            .set_arguments(php_array![
                IteratorArgument::tagged(HYDRATION_EXTENSION_TAG, None, false, Vec::new(), true),
                Reference::new("property_accessor"),
                Reference::new("ux.live_component.metadata_factory"),
                Reference::with_behavior("serializer", InvalidBehavior::Null),
                // defaults to '%kernel.secret%'
                secret.clone(),
                Reference::new("twig"),
            ]);

        container
            .register(
                "ux.live_component.batch_action_controller",
                Some(&format!("{NS}Controller\\BatchActionController")),
            )?
            .set_public(true)
            .set_arguments(php_array![Reference::new("http_kernel")]);

        container
            .register(
                "ux.live_component.event_listener.data_model_props_subscriber",
                Some(&format!("{NS}EventListener\\DataModelPropsSubscriber")),
            )?
            .add_tag("kernel.event_subscriber", PhpArray::new())
            .add_tag(
                "ux.twig_component.scoped_listener",
                php_array!["props" => php_array!["data-model", "dataModel"]],
            )
            .set_arguments(php_array![
                Reference::new("ux.twig_component.live_component_stack"),
                Reference::new("property_accessor"),
            ]);

        container
            .register(
                "ux.live_component.event_subscriber",
                Some(&format!("{NS}EventListener\\LiveComponentSubscriber")),
            )?
            .add_tag("kernel.event_subscriber", PhpArray::new())
            .add_tag(
                "container.service_subscriber",
                subscriber(COMPONENT_FACTORY, "ux.twig_component.component_factory"),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(COMPONENT_RENDERER, "ux.twig_component.component_renderer"),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_COMPONENT_HYDRATOR,
                    "ux.live_component.component_hydrator",
                ),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_COMPONENT_METADATA_FACTORY,
                    "ux.live_component.metadata_factory",
                ),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_CONTROLLER_ATTRIBUTES_CREATOR,
                    "ux.live_component.live_controller_attributes_creator",
                ),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(TWIG_ENVIRONMENT, "twig"),
            );

        container
            .register(
                "ux.live_component.live_url_subscriber",
                Some(&format!("{NS}EventListener\\LiveUrlSubscriber")),
            )?
            .add_tag("kernel.event_subscriber", PhpArray::new())
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_COMPONENT_HYDRATOR,
                    "ux.live_component.component_hydrator",
                ),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_COMPONENT_METADATA_FACTORY,
                    "ux.live_component.metadata_factory",
                ),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(ROUTER_INTERFACE, "router"),
            );

        container
            .register("ux.live_component.live_responder", Some(LIVE_RESPONDER))?
            .add_tag("kernel.reset", php_array!["method" => "reset"]);
        container.set_alias(LIVE_RESPONDER, "ux.live_component.live_responder")?;

        container
            .register(
                "ux.twig_component.live_component_stack",
                Some(&format!("{NS}Util\\LiveComponentStack")),
            )?
            .set_arguments(php_array![Reference::new(
                "ux.twig_component.component_stack"
            )]);

        container
            .register(
                "ux.live_component.intercept_child_component_render_subscriber",
                Some(&format!(
                    "{NS}EventListener\\InterceptChildComponentRenderSubscriber"
                )),
            )?
            .set_arguments(php_array![Reference::new(
                "ux.twig_component.live_component_stack"
            )])
            .add_tag(
                "container.service_subscriber",
                subscriber(COMPONENT_FACTORY, "ux.twig_component.component_factory"),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    DETERMINISTIC_TWIG_ID_CALCULATOR,
                    "ux.live_component.deterministic_id_calculator",
                ),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    CHILD_COMPONENT_PARTIAL_RENDERER,
                    "ux.live_component.child_component_partial_renderer",
                ),
            )
            .add_tag("kernel.event_subscriber", PhpArray::new())
            .add_tag(
                "ux.twig_component.scoped_listener",
                php_array!["metadata" => "live"],
            );

        container
            .register(
                "ux.live_component.child_component_partial_renderer",
                Some(CHILD_COMPONENT_PARTIAL_RENDERER),
            )?
            .set_arguments(php_array![
                Reference::new("ux.live_component.fingerprint_calculator"),
                Reference::new("ux.live_component.attribute_helper_factory"),
                Reference::new("twig"),
            ])
            .add_tag(
                "container.service_subscriber",
                subscriber(COMPONENT_FACTORY, "ux.twig_component.component_factory"),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_COMPONENT_METADATA_FACTORY,
                    "ux.live_component.metadata_factory",
                ),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_COMPONENT_HYDRATOR,
                    "ux.live_component.component_hydrator",
                ),
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_CONTROLLER_ATTRIBUTES_CREATOR,
                    "ux.live_component.live_controller_attributes_creator",
                ),
            );

        container
            .register(
                "ux.live_component.twig.component_extension",
                Some(&format!("{NS}Twig\\LiveComponentExtension")),
            )?
            .add_tag("twig.extension", PhpArray::new());

        container
            .register(
                "ux.live_component.twig.component_runtime",
                Some(&format!("{NS}Twig\\LiveComponentRuntime")),
            )?
            .set_arguments(php_array![
                Reference::new("ux.live_component.component_hydrator"),
                Reference::new("ux.twig_component.component_factory"),
                Reference::new("router"),
                Reference::new("ux.live_component.metadata_factory"),
                Reference::new("stimulus.helper"),
            ])
            .add_tag("twig.runtime", PhpArray::new());

        container
            .set_definition("cache.ux.live_component", Definition::child("cache.system"))?
            .add_tag("cache.pool", PhpArray::new());

        // Editing a private property does not rebuild the container, so
        // cached metadata would go stale in debug mode
        let metadata_cache = if container.get_parameter("kernel.debug")?.is_truthy() {
            Value::Null
        } else {
            Value::from(Reference::with_behavior(
                "cache.ux.live_component",
                InvalidBehavior::Ignore,
            ))
        };

        container
            .register(
                "ux.live_component.metadata_factory",
                Some(LIVE_COMPONENT_METADATA_FACTORY),
            )?
            .set_arguments(php_array![
                Reference::new("ux.twig_component.component_factory"),
                Reference::new("property_info"),
                Reference::new("type_info.resolver"),
                metadata_cache,
            ])
            .add_tag("kernel.reset", php_array!["method" => "reset"]);

        container
            .register(
                "ux.live_component.metadata_cache_warmer",
                Some(LiveComponentMetadataCacheWarmer::CLASS),
            )?
            .set_arguments(php_array![
                Reference::new("Psr\\Container\\ContainerInterface"),
                AbstractArgument::new(ADDED_IN_PASS),
            ])
            .add_tag("kernel.cache_warmer", PhpArray::new())
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_COMPONENT_METADATA_FACTORY,
                    "ux.live_component.metadata_factory",
                ),
            );

        container.register(COMPONENT_VALIDATOR, None)?.add_tag(
            "container.service_subscriber",
            subscriber("validator", "validator"),
        );

        container.register(
            "ux.live_component.attribute_helper_factory",
            Some(&format!("{NS}Util\\TwigAttributeHelperFactory")),
        )?;

        container
            .register(
                "ux.live_component.live_controller_attributes_creator",
                Some(LIVE_CONTROLLER_ATTRIBUTES_CREATOR),
            )?
            .set_arguments(php_array![
                Reference::new("ux.live_component.metadata_factory"),
                Reference::new("ux.live_component.component_hydrator"),
                Reference::new("ux.live_component.attribute_helper_factory"),
                Reference::new("ux.live_component.deterministic_id_calculator"),
                Reference::new("ux.live_component.fingerprint_calculator"),
                Reference::new("router"),
                Reference::new("ux.live_component.live_responder"),
                Reference::new("ux.live_component.twig.template_mapper"),
                get(&config, "fetch_credentials"),
            ]);

        container
            .register(
                "ux.live_component.add_attributes_subscriber",
                Some(&format!("{NS}EventListener\\AddLiveAttributesSubscriber")),
            )?
            .set_arguments(php_array![
                Reference::new("ux.twig_component.component_stack"),
                Reference::new("ux.live_component.twig.template_mapper"),
                Reference::new("twig"),
            ])
            .add_tag("kernel.event_subscriber", PhpArray::new())
            .add_tag(
                "ux.twig_component.scoped_listener",
                php_array!["metadata" => "live"],
            )
            .add_tag(
                "container.service_subscriber",
                subscriber(
                    LIVE_CONTROLLER_ATTRIBUTES_CREATOR,
                    "ux.live_component.live_controller_attributes_creator",
                ),
            );

        container
            .register(
                "ux.live_component.query_string_props_extractor",
                Some(&format!("{NS}Util\\RequestPropsExtractor")),
            )?
            .set_arguments(php_array![Reference::new(
                "ux.live_component.component_hydrator"
            )]);

        container
            .register(
                "ux.live_component.query_string_initializer_subscriber",
                Some(&format!("{NS}EventListener\\RequestInitializeSubscriber")),
            )?
            .set_arguments(php_array![
                Reference::new("request_stack"),
                Reference::new("ux.live_component.metadata_factory"),
                Reference::new("ux.live_component.query_string_props_extractor"),
                Reference::new("property_accessor"),
            ])
            .add_tag("kernel.event_subscriber", PhpArray::new())
            .add_tag(
                "ux.twig_component.scoped_listener",
                php_array!["metadata" => "live"],
            );

        container
            .register(
                "ux.live_component.defer_live_component_subscriber",
                Some(defer_live_component_subscriber::CLASS),
            )?
            .add_tag("kernel.event_subscriber", PhpArray::new())
            .add_tag(
                "ux.twig_component.scoped_listener",
                php_array!["metadata" => "live"],
            );

        container
            .register(
                "ux.live_component.deterministic_id_calculator",
                Some(DETERMINISTIC_TWIG_ID_CALCULATOR),
            )?
            .set_arguments(php_array![Reference::new(
                "ux.twig_component.component_stack"
            )])
            .add_tag("kernel.reset", php_array!["method" => "reset"]);
        container
            .register(
                "ux.live_component.fingerprint_calculator",
                Some(&format!("{NS}Util\\FingerprintCalculator")),
            )?
            .set_arguments(php_array![
                // default to %kernel.secret%
                secret,
                IteratorArgument::tagged(HYDRATION_EXTENSION_TAG, None, false, Vec::new(), true),
            ]);

        container.set_alias(COMPONENT_VALIDATOR_INTERFACE, COMPONENT_VALIDATOR)?;

        container
            .register(
                "form.live_collection",
                Some(&format!("{NS}Form\\Type\\LiveCollectionType")),
            )?
            .add_tag("form.type", PhpArray::new())
            .set_public(false);

        container
            .register(
                "ux.live_component.twig.template_mapper",
                Some(&format!("{NS}Twig\\TemplateMap")),
            )?
            .set_arguments(php_array![format!(
                "%kernel.build_dir%/{TEMPLATES_MAP_FILENAME}"
            )]);

        container
            .register(
                "ux.live_component.twig.cache_warmer",
                Some(&format!("{NS}Twig\\TemplateCacheWarmer")),
            )?
            .set_arguments(php_array![
                Reference::new("twig.template_iterator"),
                TEMPLATES_MAP_FILENAME,
                Parameter::new("container.build_hash"),
            ])
            .add_tag("kernel.cache_warmer", PhpArray::new());

        container
            .register(
                "ux.live_component.command.debug",
                Some(&format!("{NS}Command\\LiveComponentDebugCommand")),
            )?
            .set_arguments(php_array![
                Reference::new("ux.live_component.metadata_factory"),
                AbstractArgument::new(ADDED_IN_PASS),
            ])
            .add_tag("console.command", PhpArray::new());

        Ok(())
    }
}

/// `new AsLiveComponent(...$arguments)` from the attribute's recorded
/// arguments, by name or by position.
fn as_live_component(attribute: &AttributeMetadata) -> Result<AsLiveComponent> {
    let argument = |position: i64, name: &str| {
        attribute
            .arguments
            .get(&Key::from(name))
            .or_else(|| attribute.arguments.get(&Key::Int(position)))
            .cloned()
    };
    let string = |position: i64, name: &str| match argument(position, name) {
        Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    };
    let mut args = AsLiveComponentArgs {
        name: string(0, "name"),
        default_action: string(2, "defaultAction"),
        fetch_credentials: string(8, "fetchCredentials"),
        ..AsLiveComponentArgs::default()
    };
    if let Some(template) = string(1, "template") {
        args.template = Template::Path(template);
    }
    if let Some(expose) = argument(3, "exposePublicProps") {
        args.expose_public_props = expose.is_truthy();
    }
    if let Some(attributes_var) = string(4, "attributesVar") {
        args.attributes_var = attributes_var;
    }
    if let Some(route) = string(5, "route") {
        args.route = route;
    }
    if let Some(method) = string(6, "method") {
        args.method = method;
    }
    if let Some(Value::Int(url_reference_type)) = argument(7, "urlReferenceType") {
        args.url_reference_type = url_reference_type;
    }
    AsLiveComponent::new(args).map_err(|e| {
        Error::new(
            ErrorKind::Other(e.class.clone()),
            e.message.to_string_lossy().into_owned(),
        )
    })
}

impl PrependExtensionInterface for LiveComponentExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        // Register the form theme if TwigBundle is available
        let bundles = container.get_parameter("kernel.bundles")?;

        if isset(&bundles, "TwigBundle").is_some() {
            container.prepend_extension_config(
                "twig",
                php_array!["form_themes" => php_array!["@LiveComponent/form_theme.html.twig"]],
            );
        }

        if Self::is_asset_mapper_available(container)? {
            container.prepend_extension_config(
                "framework",
                php_array![
                    "asset_mapper" => php_array![
                        "paths" => php_array![ASSETS_DIST => "@symfony/ux-live-component"],
                    ],
                ],
            );
        }

        Ok(())
    }
}

impl ConfigurationInterface for LiveComponentExtension {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, ConfigError> {
        let tree_builder = TreeBuilder::new("live_component")?;
        let root_node = tree_builder.get_root_node();

        root_node
            .add_defaults_if_not_set()
            .children()
            .scalar_node("secret")?
            .info("The secret used to compute fingerprints and checksums")
            .before_normalization()
            .if_string()
            .then(|v| {
                let trimmed = v
                    .as_string()
                    .map_or_else(Vec::new, |s| trim(s.as_bytes()).to_vec());
                Ok(Value::from(PhpString::from(trimmed)))
            })
            .end()?
            .cannot_be_empty()?
            .default_value(Value::from("%kernel.secret%"))?
            .end()
            .enum_node("fetch_credentials")?
            .info("The default fetch credentials mode for all Live Components ('same-origin', 'include', 'omit')")
            .values(vec![
                Value::from("same-origin"),
                Value::from("include"),
                Value::from("omit"),
            ])?
            .default_value(Value::from("same-origin"))?
            .end()
            .end();

        Ok(tree_builder)
    }
}

impl ExtensionInterface for LiveComponentExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        self.load_container(configs, container)
    }

    /// `getAlias()`: `live_component`, by the naming convention.
    fn get_alias(&self) -> String {
        "live_component".to_owned()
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
