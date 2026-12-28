//! Port of `Symfony\UX\Pagination\UXPaginationBundle`.
//!
//! The bundle's configuration (the defaults of the `ux_pagination.paginator`
//! service, the named paginators, the theme and the cursor secret), its
//! services (`config/services.php`, and `config/twig.php` when `TwigBundle`
//! is active), and the package's `assets/dist` for `AssetMapper`.
//!
//! PHP's `class_exists()` of Doctrine's query builders decides whether the
//! Doctrine adapters are registered; here the features `doctrine-dbal` and
//! `doctrine-orm` decide it.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is true: the port
//! is used with symfony-asset-mapper, as stimulus-bundle depends on it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/UXPaginationBundle.php

use std::sync::OnceLock;

use php_value::constants::Registry;
use php_value::object::EnumCase;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer, lock};
use symfony_finder::{embedded, fs};
use symfony_http_kernel::bundle::AbstractBundle;

#[cfg(feature = "doctrine-dbal")]
use crate::adapter::DoctrineDbalAdapter;
#[cfg(feature = "doctrine-orm")]
use crate::adapter::DoctrineOrmAdapter;
use crate::adapter::PAGINATION_ADAPTER_INTERFACE;
use crate::config;
use crate::navigation::NavigationMode;
use crate::paginator::PAGINATOR_INTERFACE;

/// `UXPaginationBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Pagination\\UXPaginationBundle";

/// The package's directory under `vendor://`.
pub const DIR: &str = "symfony/ux-pagination";

/// The extension's alias.
const EXTENSION_ALIAS: &str = "ux_pagination";

/// The package's built assets: `\dirname(__DIR__).'/assets/dist'`.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// The message of an empty or non-string query parameter name.
const INVALID_QUERY_PARAMETER: &str = "The query parameter name must be a non-empty string.";

/// The message of an empty or non-string cursor parameter name.
const INVALID_CURSOR_PARAMETER: &str = "The cursor parameter name must be a non-empty string.";

/// The package's `translations/`, by path in the package.
const TRANSLATIONS: &[(&str, &[u8])] = &[
    (
        "translations/UXPaginationBundle.af.xlf",
        include_bytes!("../translations/UXPaginationBundle.af.xlf"),
    ),
    (
        "translations/UXPaginationBundle.ar.xlf",
        include_bytes!("../translations/UXPaginationBundle.ar.xlf"),
    ),
    (
        "translations/UXPaginationBundle.az.xlf",
        include_bytes!("../translations/UXPaginationBundle.az.xlf"),
    ),
    (
        "translations/UXPaginationBundle.be.xlf",
        include_bytes!("../translations/UXPaginationBundle.be.xlf"),
    ),
    (
        "translations/UXPaginationBundle.bg.xlf",
        include_bytes!("../translations/UXPaginationBundle.bg.xlf"),
    ),
    (
        "translations/UXPaginationBundle.bs.xlf",
        include_bytes!("../translations/UXPaginationBundle.bs.xlf"),
    ),
    (
        "translations/UXPaginationBundle.ca.xlf",
        include_bytes!("../translations/UXPaginationBundle.ca.xlf"),
    ),
    (
        "translations/UXPaginationBundle.ckb.xlf",
        include_bytes!("../translations/UXPaginationBundle.ckb.xlf"),
    ),
    (
        "translations/UXPaginationBundle.cs.xlf",
        include_bytes!("../translations/UXPaginationBundle.cs.xlf"),
    ),
    (
        "translations/UXPaginationBundle.cy.xlf",
        include_bytes!("../translations/UXPaginationBundle.cy.xlf"),
    ),
    (
        "translations/UXPaginationBundle.da.xlf",
        include_bytes!("../translations/UXPaginationBundle.da.xlf"),
    ),
    (
        "translations/UXPaginationBundle.de.xlf",
        include_bytes!("../translations/UXPaginationBundle.de.xlf"),
    ),
    (
        "translations/UXPaginationBundle.el.xlf",
        include_bytes!("../translations/UXPaginationBundle.el.xlf"),
    ),
    (
        "translations/UXPaginationBundle.en.xlf",
        include_bytes!("../translations/UXPaginationBundle.en.xlf"),
    ),
    (
        "translations/UXPaginationBundle.es.xlf",
        include_bytes!("../translations/UXPaginationBundle.es.xlf"),
    ),
    (
        "translations/UXPaginationBundle.et.xlf",
        include_bytes!("../translations/UXPaginationBundle.et.xlf"),
    ),
    (
        "translations/UXPaginationBundle.eu.xlf",
        include_bytes!("../translations/UXPaginationBundle.eu.xlf"),
    ),
    (
        "translations/UXPaginationBundle.fa.xlf",
        include_bytes!("../translations/UXPaginationBundle.fa.xlf"),
    ),
    (
        "translations/UXPaginationBundle.fi.xlf",
        include_bytes!("../translations/UXPaginationBundle.fi.xlf"),
    ),
    (
        "translations/UXPaginationBundle.fr.xlf",
        include_bytes!("../translations/UXPaginationBundle.fr.xlf"),
    ),
    (
        "translations/UXPaginationBundle.gl.xlf",
        include_bytes!("../translations/UXPaginationBundle.gl.xlf"),
    ),
    (
        "translations/UXPaginationBundle.he.xlf",
        include_bytes!("../translations/UXPaginationBundle.he.xlf"),
    ),
    (
        "translations/UXPaginationBundle.hr.xlf",
        include_bytes!("../translations/UXPaginationBundle.hr.xlf"),
    ),
    (
        "translations/UXPaginationBundle.hu.xlf",
        include_bytes!("../translations/UXPaginationBundle.hu.xlf"),
    ),
    (
        "translations/UXPaginationBundle.hy.xlf",
        include_bytes!("../translations/UXPaginationBundle.hy.xlf"),
    ),
    (
        "translations/UXPaginationBundle.id.xlf",
        include_bytes!("../translations/UXPaginationBundle.id.xlf"),
    ),
    (
        "translations/UXPaginationBundle.it.xlf",
        include_bytes!("../translations/UXPaginationBundle.it.xlf"),
    ),
    (
        "translations/UXPaginationBundle.ja.xlf",
        include_bytes!("../translations/UXPaginationBundle.ja.xlf"),
    ),
    (
        "translations/UXPaginationBundle.ko.xlf",
        include_bytes!("../translations/UXPaginationBundle.ko.xlf"),
    ),
    (
        "translations/UXPaginationBundle.lb.xlf",
        include_bytes!("../translations/UXPaginationBundle.lb.xlf"),
    ),
    (
        "translations/UXPaginationBundle.lt.xlf",
        include_bytes!("../translations/UXPaginationBundle.lt.xlf"),
    ),
    (
        "translations/UXPaginationBundle.lv.xlf",
        include_bytes!("../translations/UXPaginationBundle.lv.xlf"),
    ),
    (
        "translations/UXPaginationBundle.mk.xlf",
        include_bytes!("../translations/UXPaginationBundle.mk.xlf"),
    ),
    (
        "translations/UXPaginationBundle.mn.xlf",
        include_bytes!("../translations/UXPaginationBundle.mn.xlf"),
    ),
    (
        "translations/UXPaginationBundle.my.xlf",
        include_bytes!("../translations/UXPaginationBundle.my.xlf"),
    ),
    (
        "translations/UXPaginationBundle.nb.xlf",
        include_bytes!("../translations/UXPaginationBundle.nb.xlf"),
    ),
    (
        "translations/UXPaginationBundle.nl.xlf",
        include_bytes!("../translations/UXPaginationBundle.nl.xlf"),
    ),
    (
        "translations/UXPaginationBundle.nn.xlf",
        include_bytes!("../translations/UXPaginationBundle.nn.xlf"),
    ),
    (
        "translations/UXPaginationBundle.no.xlf",
        include_bytes!("../translations/UXPaginationBundle.no.xlf"),
    ),
    (
        "translations/UXPaginationBundle.pl.xlf",
        include_bytes!("../translations/UXPaginationBundle.pl.xlf"),
    ),
    (
        "translations/UXPaginationBundle.pt.xlf",
        include_bytes!("../translations/UXPaginationBundle.pt.xlf"),
    ),
    (
        "translations/UXPaginationBundle.pt_BR.xlf",
        include_bytes!("../translations/UXPaginationBundle.pt_BR.xlf"),
    ),
    (
        "translations/UXPaginationBundle.ro.xlf",
        include_bytes!("../translations/UXPaginationBundle.ro.xlf"),
    ),
    (
        "translations/UXPaginationBundle.ru.xlf",
        include_bytes!("../translations/UXPaginationBundle.ru.xlf"),
    ),
    (
        "translations/UXPaginationBundle.sk.xlf",
        include_bytes!("../translations/UXPaginationBundle.sk.xlf"),
    ),
    (
        "translations/UXPaginationBundle.sl.xlf",
        include_bytes!("../translations/UXPaginationBundle.sl.xlf"),
    ),
    (
        "translations/UXPaginationBundle.sq.xlf",
        include_bytes!("../translations/UXPaginationBundle.sq.xlf"),
    ),
    (
        "translations/UXPaginationBundle.sr_Cyrl.xlf",
        include_bytes!("../translations/UXPaginationBundle.sr_Cyrl.xlf"),
    ),
    (
        "translations/UXPaginationBundle.sr_Latn.xlf",
        include_bytes!("../translations/UXPaginationBundle.sr_Latn.xlf"),
    ),
    (
        "translations/UXPaginationBundle.sr_RS.xlf",
        include_bytes!("../translations/UXPaginationBundle.sr_RS.xlf"),
    ),
    (
        "translations/UXPaginationBundle.sv.xlf",
        include_bytes!("../translations/UXPaginationBundle.sv.xlf"),
    ),
    (
        "translations/UXPaginationBundle.th.xlf",
        include_bytes!("../translations/UXPaginationBundle.th.xlf"),
    ),
    (
        "translations/UXPaginationBundle.tl.xlf",
        include_bytes!("../translations/UXPaginationBundle.tl.xlf"),
    ),
    (
        "translations/UXPaginationBundle.tr.xlf",
        include_bytes!("../translations/UXPaginationBundle.tr.xlf"),
    ),
    (
        "translations/UXPaginationBundle.uk.xlf",
        include_bytes!("../translations/UXPaginationBundle.uk.xlf"),
    ),
    (
        "translations/UXPaginationBundle.ur.xlf",
        include_bytes!("../translations/UXPaginationBundle.ur.xlf"),
    ),
    (
        "translations/UXPaginationBundle.uz.xlf",
        include_bytes!("../translations/UXPaginationBundle.uz.xlf"),
    ),
    (
        "translations/UXPaginationBundle.vi.xlf",
        include_bytes!("../translations/UXPaginationBundle.vi.xlf"),
    ),
    (
        "translations/UXPaginationBundle.zh.xlf",
        include_bytes!("../translations/UXPaginationBundle.zh.xlf"),
    ),
    (
        "translations/UXPaginationBundle.zh_CN.xlf",
        include_bytes!("../translations/UXPaginationBundle.zh_CN.xlf"),
    ),
    (
        "translations/UXPaginationBundle.zh_TW.xlf",
        include_bytes!("../translations/UXPaginationBundle.zh_TW.xlf"),
    ),
];

/// `final class UXPaginationBundle extends AbstractBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxPaginationBundle;

impl UxPaginationBundle {
    /// `new UXPaginationBundle()`.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        // getPath(): \dirname(__DIR__), the package directory (a
        // directory of the embedded files holds a file).
        embedded::embed(&format!("{DIR}/composer.json"), b"");
        embedded::embed(&format!("{DIR}/src/UXPaginationBundle.php"), b"");
        for (file, contents) in TRANSLATIONS {
            embedded::embed(&format!("{DIR}/{file}"), contents);
        }
        Self::at(format!("vendor://{DIR}"))
    }

    /// `new UXPaginationBundle()` of a package installed at `path` (its
    /// `getPath()`, where `TwigBundle` finds `templates/`), as the root
    /// package of a checkout is.
    #[must_use]
    pub fn at(path: impl Into<String>) -> AbstractBundle<Self> {
        AbstractBundle::new(CLASS, Self)
            .with_path(path)
            .with_extension_alias(EXTENSION_ALIAS)
    }

    /// `prependExtension()`: the package's `assets/dist` for `AssetMapper`.
    pub fn prepend(container: &mut ContainerBuilder) -> DiResult<()> {
        if !Self::is_asset_mapper_available(container)? {
            return Ok(());
        }

        container.prepend_extension_config(
            "framework",
            php_array![
                "asset_mapper" => php_array![
                    "paths" => php_array![ASSETS_DIST => "@symfony/ux-pagination"],
                ],
            ],
        );
        Ok(())
    }

    /// `isAssetMapperAvailable($builder)`.
    fn is_asset_mapper_available(container: &ContainerBuilder) -> DiResult<bool> {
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
        Ok(fs::is_file(file.as_bytes()))
    }
}

/// `$value[$key]` when it is set and not null.
fn isset(value: &Value, key: &str) -> Option<Value> {
    value
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .filter(|v| !v.is_null())
        .cloned()
}

/// `$array[$key]`, or null.
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or_default()
}

/// The enums the configuration knows: `NavigationMode`.
fn enums() -> &'static Registry {
    static ENUMS: OnceLock<Registry> = OnceLock::new();
    ENUMS.get_or_init(|| {
        let mut registry = Registry::empty();
        let cases = [
            NavigationMode::Sliding,
            NavigationMode::Fixed,
            NavigationMode::Full,
        ]
        .into_iter()
        .map(|mode| {
            EnumCase::new(
                NavigationMode::CLASS,
                mode.name(),
                Some(Value::from(mode.value())),
            )
        })
        .collect();
        registry.define_enum(NavigationMode::CLASS, cases);
        registry
    })
}

/// `NavigationMode::Sliding`, as the configuration gives it.
fn sliding() -> Value {
    enums()
        .constant(&format!("{}::Sliding", NavigationMode::CLASS))
        .cloned()
        .unwrap_or_default()
}

/// `!\is_string($value) || '' === trim($value)`.
fn is_blank(value: &Value) -> bool {
    match value {
        Value::String(value) => value
            .as_bytes()
            .iter()
            .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b)),
        _ => true,
    }
}

/// `(new Target($name))->getParsedName()`: the name in camel case,
/// without the characters that are not letters or digits.
fn target_parsed_name(name: &str) -> String {
    // lcfirst(str_replace(' ', '', ucwords(preg_replace('/[^a-zA-Z0-9\x7f-\xff]++/', ' ', $name))))
    let mut out = Vec::with_capacity(name.len());
    let mut upper_next = true;
    for &b in name.as_bytes() {
        if b.is_ascii_alphanumeric() || b >= 0x7f {
            out.push(if upper_next {
                b.to_ascii_uppercase()
            } else {
                b
            });
            upper_next = false;
        } else {
            upper_next = true;
        }
    }
    if let Some(first) = out.first_mut() {
        first.make_ascii_lowercase();
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `preg_match('/^[a-zA-Z_][a-zA-Z0-9_.-]*$/D', $name)`.
fn is_valid_paginator_name(name: &[u8]) -> bool {
    let Some((first, rest)) = name.split_first() else {
        return false;
    };
    (first.is_ascii_alphabetic() || *first == b'_')
        && rest
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// The `validate()->always()` closure of `paginators`: every name is a
/// valid autowiring target, and no two names give the same one.
fn validate_paginator_names(paginators: Value) -> Result<Value, ConfigError> {
    let Value::Array(array) = &paginators else {
        return Ok(paginators);
    };
    let mut targets: Vec<(String, String)> = Vec::new();
    for (key, _) in array.iter() {
        let name = String::from_utf8_lossy(&key.bytes()).into_owned();
        if !is_valid_paginator_name(name.as_bytes()) {
            return Err(ConfigError::new(
                ConfigClass::InvalidConfiguration,
                format!(
                    "Invalid paginator name \"{name}\": use letters, digits, dots, dashes or underscores, and start with a letter or underscore."
                ),
            ));
        }

        let target = target_parsed_name(&name);
        if let Some((_, first)) = targets.iter().find(|(t, _)| *t == target) {
            return Err(ConfigError::new(
                ConfigClass::InvalidConfiguration,
                format!(
                    "Paginator names \"{first}\" and \"{name}\" resolve to the same autowiring target \"{target}\"."
                ),
            ));
        }

        targets.push((target, name));
    }
    Ok(paginators)
}

impl ConfigurableInterface for UxPaginationBundle {
    #[expect(
        clippy::too_many_lines,
        reason = "one fluent tree, as upstream's configure() builds it"
    )]
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        let max_per_page = i64::MAX - 1;
        definition
            .root_node()
            .add_defaults_if_not_set()
            .children()
            .integer_node("items_per_page")?
            .default_value(Value::from(20))?
            .min(1)?
            .max(max_per_page)?
            .info("Default number of items per page")
            .end()
            .integer_node("max_offset")?
            .default_value(Value::from(100_000))?
            .min(0)?
            .info(
                "Maximum offset accepted by numbered pagination; use cursor pagination for larger datasets",
            )
            .end()
            .scalar_node("page_parameter")?
            .default_value(Value::from("page"))?
            .cannot_be_empty()?
            .info("Query parameter name for page number")
            .validate()
            .if_true_with(is_blank)
            .then_invalid(INVALID_QUERY_PARAMETER)
            .end()?
            .end()
            .scalar_node("cursor_parameter")?
            .default_value(Value::from("cursor"))?
            .cannot_be_empty()?
            .info("Query parameter name for the cursor (cursor-based pagination)")
            .validate()
            .if_true_with(is_blank)
            .then_invalid(INVALID_CURSOR_PARAMETER)
            .end()?
            .end()
            .array_node("navigation", None)?
            .add_defaults_if_not_set()
            .children()
            .enum_node("mode")?
            .enum_fqcn(NavigationMode::CLASS, enums())?
            .default_value(sliding())?
            .info("Default numbered navigation mode")
            .end()
            .integer_node("size")?
            .default_value(Value::from(5))?
            .min(1)?
            .info("Default navigation window size")
            .end()
            .end()
            .end()
            .scalar_node("theme")?
            .default_value(Value::from("@UXPagination/theme/default.html.twig"))?
            .cannot_be_empty()?
            .info("Twig template used to render pagination")
            .validate()
            .if_true_with(is_blank)
            .then_invalid("The pagination theme must be a non-empty Twig template name.")
            .end()?
            .end()
            .array_node("cursor", None)?
            .add_defaults_if_not_set()
            .children()
            .scalar_node("secret")?
            .default_value(Value::from("%kernel.secret%"))?
            .info("The secret used to sign opaque cursors")
            .end()
            .end()
            .end()
            .array_node("paginators", None)?
            .use_attribute_as_key("name", true)
            .normalize_keys(false)
            .array_prototype()?
            .children()
            .integer_node("items_per_page")?
            .min(1)?
            .max(max_per_page)?
            .end()
            .integer_node("max_offset")?
            .min(0)?
            .end()
            .scalar_node("page_parameter")?
            .cannot_be_empty()?
            .validate()
            .if_true_with(is_blank)
            .then_invalid(INVALID_QUERY_PARAMETER)
            .end()?
            .end()
            .scalar_node("cursor_parameter")?
            .cannot_be_empty()?
            .validate()
            .if_true_with(is_blank)
            .then_invalid(INVALID_CURSOR_PARAMETER)
            .end()?
            .end()
            .array_node("navigation", None)?
            .children()
            .enum_node("mode")?
            .enum_fqcn(NavigationMode::CLASS, enums())?
            .end()
            .integer_node("size")?
            .min(1)?
            .end()
            .end()
            .end()
            .end()
            .end()
            .validate()
            .always_then(validate_paginator_names)
            .end()?
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXPaginationBundle.php").into_bytes()
    }
}

/// `@phpstan-type PaginatorConfig`.
#[derive(Debug, Clone)]
struct PaginatorConfig {
    items_per_page: Value,
    max_offset: Value,
    page_parameter: Value,
    cursor_parameter: Value,
    navigation_mode: Value,
    navigation_size: Value,
}

impl PaginatorConfig {
    /// The root configuration's defaults.
    fn defaults(config: &PhpArray) -> Self {
        let navigation = get(config, "navigation");
        let navigation = navigation.as_array().cloned().unwrap_or_default();
        Self {
            items_per_page: get(config, "items_per_page"),
            max_offset: get(config, "max_offset"),
            page_parameter: get(config, "page_parameter"),
            cursor_parameter: get(config, "cursor_parameter"),
            navigation_mode: get(&navigation, "mode"),
            navigation_size: get(&navigation, "size"),
        }
    }

    /// `mergePaginatorConfig($defaults, $config)`: `$config[...] ?? $defaults[...]`.
    fn merge(&self, config: &PhpArray) -> Self {
        let or = |value: Value, default: &Value| {
            if value.is_null() {
                default.clone()
            } else {
                value
            }
        };
        let navigation = get(config, "navigation");
        let navigation = navigation.as_array().cloned().unwrap_or_default();
        Self {
            items_per_page: or(get(config, "items_per_page"), &self.items_per_page),
            max_offset: or(get(config, "max_offset"), &self.max_offset),
            page_parameter: or(get(config, "page_parameter"), &self.page_parameter),
            cursor_parameter: or(get(config, "cursor_parameter"), &self.cursor_parameter),
            navigation_mode: or(get(&navigation, "mode"), &self.navigation_mode),
            navigation_size: or(get(&navigation, "size"), &self.navigation_size),
        }
    }

    /// `configurePaginator($definition, $config)`.
    fn configure(&self, definition: &Definition) {
        definition.set_argument("$defaultPerPage", self.items_per_page.clone());
        definition.set_argument("$defaultPageParam", self.page_parameter.clone());
        definition.set_argument("$defaultCursorParam", self.cursor_parameter.clone());
        definition.set_argument("$defaultMaxOffset", self.max_offset.clone());
        definition.set_argument("$defaultNavigationMode", self.navigation_mode.clone());
        definition.set_argument("$defaultNavigationSize", self.navigation_size.clone());
    }
}

impl ConfigurableExtensionInterface for UxPaginationBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        Self::prepend(&mut lock(container))
    }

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

        let twig_bundle = {
            let mut builder = lock(container);

            let mut cursor_secret = get(
                &get(config, "cursor")
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
                "secret",
            );
            if cursor_secret.is_null() {
                cursor_secret = Value::from("");
            }
            if Value::from("%kernel.secret%").identical(&cursor_secret)
                && !builder.has_parameter("kernel.secret")
            {
                cursor_secret = Value::from("");
            }
            builder
                .get_definition("ux_pagination.cursor_codec")?
                .set_argument("$secret", cursor_secret);

            let defaults = PaginatorConfig::defaults(config);
            defaults.configure(&builder.get_definition("ux_pagination.paginator")?);

            let paginators = get(config, "paginators");
            for (name, paginator_config) in
                paginators.as_array().cloned().unwrap_or_default().iter()
            {
                let name = String::from_utf8_lossy(&name.bytes()).into_owned();
                let service_id = format!("ux_pagination.paginator.{name}");
                let definition = builder
                    .get_definition("ux_pagination.paginator")?
                    .clone_object();
                definition.set_public(false);
                defaults
                    .merge(&paginator_config.as_array().cloned().unwrap_or_default())
                    .configure(&definition);
                builder.set_definition(&service_id, definition)?;
                builder.register_alias_for_argument(
                    &service_id,
                    PAGINATOR_INTERFACE,
                    Some(&format!("{name}.paginator")),
                    Some(&name),
                )?;
            }

            let bundles = if builder.has_parameter("kernel.bundles") {
                builder.get_parameter("kernel.bundles")?
            } else {
                Value::Array(PhpArray::new())
            };
            drop(builder);
            isset(&bundles, "TwigBundle").is_some()
        };

        if twig_bundle {
            configurator.import(
                "../config/twig.php",
                None,
                IgnoreErrors::Bool(false),
                &Value::Null,
            )?;
            lock(container)
                .get_definition("ux_pagination.renderer")?
                .set_argument("$defaultTheme", get(config, "theme"));
        }

        #[cfg(feature = "doctrine-orm")]
        {
            // `class_exists(\Doctrine\ORM\QueryBuilder::class)`.
            let definition = Definition::new(Some(DoctrineOrmAdapter::CLASS), PhpArray::new());
            definition.add_tag("ux_pagination.adapter", PhpArray::new());
            let mut builder = lock(container);
            builder.set_definition("ux_pagination.adapter.doctrine_orm", definition)?;
            builder.set_alias(
                DoctrineOrmAdapter::CLASS,
                "ux_pagination.adapter.doctrine_orm",
            )?;
        }

        #[cfg(feature = "doctrine-dbal")]
        {
            // `class_exists(\Doctrine\DBAL\Query\QueryBuilder::class)`.
            let definition = Definition::new(Some(DoctrineDbalAdapter::CLASS), PhpArray::new());
            definition.add_tag("ux_pagination.adapter", PhpArray::new());
            let mut builder = lock(container);
            builder.set_definition("ux_pagination.adapter.doctrine_dbal", definition)?;
            builder.set_alias(
                DoctrineDbalAdapter::CLASS,
                "ux_pagination.adapter.doctrine_dbal",
            )?;
        }

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        config::php_files()
    }
}

impl AbstractBundleSubclass for UxPaginationBundle {
    fn build(&self, container: &mut ContainerBuilder) -> DiResult<()> {
        container
            .register_for_autoconfiguration(PAGINATION_ADAPTER_INTERFACE)
            .add_tag("ux_pagination.adapter", PhpArray::new());
        Ok(())
    }
}
