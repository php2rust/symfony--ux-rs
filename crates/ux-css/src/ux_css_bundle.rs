//! Port of `Symfony\UX\Css\UXCssBundle`: the configuration `ux_css` and the
//! services of the package.
//!
//! Upstream: symfony/ux-css src/UXCssBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the validator shares its engine, as PHP shares objects"
)]

use std::path::Path;
use std::sync::Arc;

use php_value::serialize::serialize;
use php_value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::NodeBuilder;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, ServicesConfigurator, service, service_closure,
};
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_finder::embedded;
use symfony_finder::fs::is_file;
use symfony_http_kernel::bundle::AbstractBundle;

use crate::cache_warmer::stylesheet_cache_warmer::CLASS as STYLESHEET_CACHE_WARMER;
use crate::dependency_injection::compiler::reference_dump_pass::ReferenceDumpPass;
use crate::dependency_injection::compiler::template_iterator_pass::TemplateIteratorPass;
use crate::dependency_injection::service_objects::{
    CLASS_NAME_GENERATOR, CSS_GENERATOR, ENGINE, STATIC_CSS, STYLE_VALIDATOR,
    class_name_generator_arguments, di_error, text,
};
use crate::dumper::stylesheet_dumper::CLASS as STYLESHEET_DUMPER;
use crate::dumper::template_scanner::CLASS as TEMPLATE_SCANNER;
use crate::engine::class_name_generator::ClassNameGenerator;
use crate::engine::{Engine, panda_config, static_css};
use crate::event_listener::stylesheet_listener::CLASS as STYLESHEET_LISTENER;
use crate::exception::Error;
use crate::php;
use crate::twig::css_extension::{CLASS as CSS_EXTENSION, project_config};
use crate::twig::css_node_visitor::CLASS as CSS_NODE_VISITOR;
use crate::twig::css_runtime::CLASS as CSS_RUNTIME;
use crate::validation::StyleValidator;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\UXCssBundle";

/// The directory of the package under `vendor/`.
pub const DIR: &str = "symfony/ux-css";

const EXTENSION_ALIAS: &str = "ux_css";

const ASSET_MAPPER_INTERFACE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperInterface";

/// `UXCssBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxCssBundle;

impl UxCssBundle {
    /// `new UXCssBundle()`.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        // getPath(): \dirname(__DIR__), the package directory (a directory
        // of the embedded files holds a file).
        embedded::embed(&format!("{DIR}/composer.json"), b"");
        embedded::embed(&format!("{DIR}/src/UXCssBundle.php"), b"");
        Self::at(format!("vendor://{DIR}"))
    }

    /// The bundle of a package installed at `path`.
    #[must_use]
    pub fn at(path: impl Into<String>) -> AbstractBundle<Self> {
        AbstractBundle::new(CLASS, Self)
            .with_path(path)
            .with_extension_alias(EXTENSION_ALIAS)
    }
}

/// A map of the configuration: its keys are the names of the user.
fn add_map<P: Clone + 'static>(
    children: &NodeBuilder<P>,
    name: &str,
    info: &str,
    key: &str,
) -> Result<(), ConfigError> {
    children
        .array_node(name, None)?
        .info(info)
        .normalize_keys(false)
        .use_attribute_as_key(key, true)
        .variable_prototype()?
        .end()
        .end();
    Ok(())
}

/// `preflight` of `configure()`.
fn add_preflight<P: Clone + 'static>(children: &NodeBuilder<P>) -> Result<(), ConfigError> {
    children
        .array_node("preflight", None)?
        .info("Write a CSS reset in the \"reset\" layer. Use \"scope\" to limit it to a part of the page, and \"level\" to choose between the parent of the elements (\"parent\") or the elements themselves (\"element\").")
        .can_be_enabled(None)?
        .validate()
        .if_true_with(|preflight| {
            let has = |key| {
                preflight
                    .as_array()
                    .is_some_and(|preflight| php::get(preflight, key).is_some())
            };
            Ok::<_, ConfigError>(has("level") && !has("scope"))
        })
        .then_invalid("The \"scope\" option is required when the \"level\" option is set.")
        .end()?
        .children()
        .string_node("scope")?
        .info("A selector, like \".reset\": the reset only applies to what it matches.")
        .cannot_be_empty()?
        .end()
        .enum_node("level")?
        .info("\"parent\" writes the reset for the elements inside the scope, \"element\" for the elements that have it. \"parent\" when not set.")
        .values(vec!["parent".into(), "element".into()])?
        .end()
        .end()
        .end();
    Ok(())
}

/// `static_css` of `configure()`.
fn add_static_css<P: Clone + 'static>(children: &NodeBuilder<P>) -> Result<(), ConfigError> {
    children
        .array_node("static_css", None)?
        .info("Values to write in the stylesheet even when no template uses them as is, for css() calls with dynamic values.")
        .add_defaults_if_not_set()
        .children()
        .array_node("css", None)?
        .array_prototype()?
        .children()
        .array_node("properties", None)?
        .info("The values of each property, or \"*\" for every value it declares.")
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .before_normalization()
        .cast_to_array()
        .end()?
        .scalar_prototype()?
        .end()
        .end()
        .end()
        .array_node("conditions", None)?
        .info("Conditions and breakpoints each value is also written for.")
        .scalar_prototype()?
        .end()
        .end()
        .boolean_node("responsive")?
        .info("Also write each value for every breakpoint.")
        .default_false()?
        .end()
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

impl ConfigurableInterface for UxCssBundle {
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        let children = definition.root_node().children();
        children
            .enum_node("default_tokens")?
            .info("\"panda\" adds the default tokens of Panda CSS under the tokens of the project.")
            .values(vec![Value::Null, "panda".into()])?
            .default_null()?
            .end();
        add_map(
            &children,
            "tokens",
            "Raw values, grouped by category: colors, spacing, sizes, radii, fontSizes, fontWeights, lineHeights, letterSpacings, fonts, shadows, borders, borderWidths, blurs, zIndex, opacity, cursor, aspectRatios, gradients, assets, animations, containerNames, durations, easings.",
            "category",
        )?;
        add_map(
            &children,
            "semantic_tokens",
            "References to other tokens, like \"{colors.blue.500}\". A value with a \"base\" key changes with the conditions it lists.",
            "category",
        )?;
        add_map(
            &children,
            "conditions",
            "Added to Panda's default conditions, or replacing the one with the same name. A selector with \"&\", or an at-rule.",
            "name",
        )?;
        children
            .array_node("breakpoints", None)?
            .info("Minimum widths, replacing Panda's default breakpoints.")
            .normalize_keys(false)
            .use_attribute_as_key("name", true)
            .scalar_prototype()?
            .end()
            .end()
            .array_node("utilities", None)?
            .info("Properties that css() does not know. One with the name of a default property is merged into it.")
            .normalize_keys(false)
            .use_attribute_as_key("name", true)
            .array_prototype()?
            .children()
            .string_node("class_name")?
            .info("The start of the class names, like \"stg\" for \"stg_auto\".")
            .cannot_be_empty()?
            .end()
            .variable_node("values")?
            .info("The values it accepts: a token category, like \"spacing\", a list of values, or a map of names to CSS values.")
            .end()
            .end()
            .end()
            .end()
            .boolean_node("strict_tokens")?
            .info("Only accept tokens for properties bound to a token category; raw values must be written between brackets.")
            .default_true()?
            .end()
            .boolean_node("strict_property_values")?
            .info("Only accept the keywords of a property whose grammar is made of keywords.")
            .default_true()?
            .end();
        add_preflight(&children)?;
        add_static_css(&children)
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXCssBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for UxCssBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        let is_available = is_asset_mapper_available(&lock(container))?;
        if is_available {
            let paths = php_array! { "%kernel.project_dir%/var/ux_css" => "ux_css" };
            lock(container).prepend_extension_config(
                "framework",
                php_array! { "asset_mapper" => php_array! { "paths" => paths } },
            );
        }
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        let project = project_config(config).map_err(|e| di_error(&e))?;
        let empty = PhpArray::new();
        let static_rules = php::get_array(config, "static_css")
            .and_then(|static_css| php::get_array(static_css, "css"))
            .unwrap_or(&empty);
        let strictness = ["strict_tokens", "strict_property_values"]
            .map(|option| php::get(config, option).is_some_and(Value::is_truthy));
        validate_static_css(&project, static_rules, strictness).map_err(|e| di_error(&e))?;

        let builder = lock(container);
        let debug = builder.get_parameter("kernel.debug")?.is_truthy();
        let bundles = builder.get_parameter("kernel.bundles")?;
        drop(builder);

        let services = configurator.services()?;
        let project = Project {
            config: &project,
            strictness,
            static_rules,
            debug,
        };
        project.set_style_services(&services)?;
        let has_twig = bundles
            .as_array()
            .is_some_and(|bundles| php::get(bundles, "TwigBundle").is_some());
        if has_twig {
            project.set_stylesheet_services(&services)?;
        }
        Ok(())
    }
}

impl AbstractBundleSubclass for UxCssBundle {
    fn build(&self, container: &mut ContainerBuilder) -> DiResult<()> {
        container.add_compiler_pass(
            Pass::new(TemplateIteratorPass),
            PassType::BeforeOptimization,
            0,
        )?;
        if container.get_parameter("kernel.debug")?.is_truthy() {
            container.add_compiler_pass(
                Pass::new(ReferenceDumpPass),
                PassType::BeforeOptimization,
                0,
            )?;
        }
        Ok(())
    }
}

/// What the services take from the configuration.
#[derive(Debug, Clone, Copy)]
struct Project<'a> {
    config: &'a PhpArray,
    /// `strict_tokens` and `strict_property_values`.
    strictness: [bool; 2],
    static_rules: &'a PhpArray,
    debug: bool,
}

impl Project<'_> {
    /// `$configHash`.
    fn hash(self) -> String {
        let inputs = PhpArray::list([
            Value::Array(self.config.clone()),
            Value::Array(PhpArray::list(self.strictness.map(Value::Bool))),
            Value::Array(self.static_rules.clone()),
        ]);
        php::xxh128(serialize(&Value::Array(inputs)).as_bytes())
    }

    /// The services that every application has.
    fn set_style_services(self, services: &ServicesConfigurator) -> DiResult<()> {
        let generator = ClassNameGenerator::from_panda_config(&panda_config::create(self.config))
            .map_err(|e| di_error(&e))?;
        let [strict_tokens, strict_property_values] = self.strictness;
        let in_debug = |value: Value| if self.debug { value } else { Value::Null };
        services
            .set(
                Some("ux_css.class_name_generator"),
                Some(CLASS_NAME_GENERATOR),
            )?
            .args(class_name_generator_arguments(&generator))?;
        services
            .set(Some("ux_css.engine"), Some(ENGINE))?
            .factory(php_array![ENGINE, "fromProjectConfig"])?
            .args(php_array![self.config.clone()])?;
        services
            .set(Some("ux_css.css_generator"), Some(CSS_GENERATOR))?
            .args(php_array![service("ux_css.engine")])?;
        services
            .set(Some("ux_css.validator"), Some(STYLE_VALIDATOR))?
            .args(php_array![
                service("ux_css.engine"),
                strict_tokens,
                strict_property_values,
            ])?;
        services
            .set(Some("ux_css.twig.runtime"), Some(CSS_RUNTIME))?
            .args(php_array![
                service("ux_css.class_name_generator"),
                in_debug(service_closure("ux_css.validator").into()),
                in_debug("%kernel.cache_dir%/ux_css/classes.json".into()),
                in_debug(service("logger").null_on_invalid().into()),
            ])?
            .tag("twig.runtime", PhpArray::new())?
            .tag("monolog.logger", php_array!["channel" => "ux_css"])?;
        services
            .set(Some("ux_css.twig.node_visitor"), Some(CSS_NODE_VISITOR))?
            .args(php_array![
                service_closure("ux_css.engine"),
                service_closure("ux_css.validator"),
            ])?;
        services
            .set(Some("ux_css.twig.extension"), Some(CSS_EXTENSION))?
            .args(php_array![service("ux_css.twig.node_visitor")])?
            .tag("twig.extension", PhpArray::new())?;
        Ok(())
    }

    /// The services that write the stylesheet of the templates.
    fn set_stylesheet_services(self, services: &ServicesConfigurator) -> DiResult<()> {
        services
            .set(Some("ux_css.static_css"), Some(STATIC_CSS))?
            .args(php_array![service("ux_css.engine")])?;
        services
            .set(Some("ux_css.template_scanner"), Some(TEMPLATE_SCANNER))?
            .args(php_array![
                service("twig"),
                service("ux_css.twig.node_visitor"),
            ])?;
        services
            .set(Some("ux_css.stylesheet_dumper"), Some(STYLESHEET_DUMPER))?
            .args(php_array![
                service("ux_css.template_scanner"),
                service("ux_css.css_generator"),
                service("twig"),
                service_closure("twig.template_iterator"),
                "%kernel.cache_dir%/ux_css/index.json",
                "%kernel.project_dir%/var/ux_css/styles.css",
                "%kernel.debug%",
                service("ux_css.static_css"),
                self.static_rules.clone(),
                "%kernel.cache_dir%/ux_css/classes.json",
                self.hash(),
            ])?;
        services
            .set(Some("ux_css.cache_warmer"), Some(STYLESHEET_CACHE_WARMER))?
            .args(php_array![service("ux_css.stylesheet_dumper")])?
            .tag("kernel.cache_warmer", PhpArray::new())?;
        if self.debug {
            // below the AssetMapper dev server (35), so that only page
            // requests list the templates again
            services
                .set(
                    Some("ux_css.stylesheet_listener"),
                    Some(STYLESHEET_LISTENER),
                )?
                .args(php_array![service("ux_css.stylesheet_dumper")])?
                .tag(
                    "kernel.event_listener",
                    php_array!["event" => "kernel.request", "priority" => 34],
                )?;
        }
        Ok(())
    }
}

/// `validateStaticCss()`.
fn validate_static_css(
    project: &PhpArray,
    rules: &PhpArray,
    [strict_tokens, strict_property_values]: [bool; 2],
) -> Result<(), Error> {
    if rules.is_empty() {
        return Ok(());
    }
    let engine = Arc::new(Engine::from_project_config(project));
    let validator = StyleValidator::new(Arc::clone(&engine))
        .strict_tokens(strict_tokens)
        .strict_property_values(strict_property_values);
    for styles in static_css::styles(&engine, rules)? {
        validator.validate(&styles).map_err(|error| match error {
            Error::InvalidStyle(message) => Error::invalid_configuration(format!(
                "The ux_css.static_css rules are invalid: {message}"
            )),
            other => other,
        })?;
    }
    Ok(())
}

/// `isAssetMapperAvailable()`.
fn is_asset_mapper_available(builder: &ContainerBuilder) -> DiResult<bool> {
    let registry = builder.class_registry();
    if registry.class(ASSET_MAPPER_INTERFACE).is_none() {
        return Ok(false);
    }
    let bundles = builder.get_parameter("kernel.bundles_metadata")?;
    let empty = PhpArray::new();
    let bundles = bundles.as_array().unwrap_or(&empty);
    let Some(framework) = php::get_array(bundles, "FrameworkBundle") else {
        return Ok(false);
    };
    if php::get(bundles, "AssetMapperBundle").is_some() {
        return Ok(true);
    }
    let path = php::get(framework, "path").map_or_default(text);
    let file = format!("{path}/Resources/config/asset_mapper.php");
    Ok(is_file(file.as_bytes()) || Path::new(&file).is_file())
}
