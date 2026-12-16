//! Port of `Symfony\UX\Autocomplete\DependencyInjection\AutocompleteExtension`:
//! the autocomplete services, and the form theme and asset paths of the
//! bundle.
//!
//! PHP's `interface_exists(AssetMapperInterface::class)` is a lookup in
//! the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/DependencyInjection/AutocompleteExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "attribute configurators are shared (Arc), as the container stores them"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::argument::AbstractArgument;
use symfony_dependency_injection::extension::{
    Extension, ExtensionInterface, PrependExtensionInterface,
};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference, Result};
use symfony_finder::fs;

use super::autocomplete_form_type_pass::{AUTOCOMPLETE_FIELD_TAG, ENTITY_AUTOCOMPLETE_FIELD_TAG};
use crate::checksum::checksum_calculator;
use crate::controller::autocomplete_controller;
use crate::doctrine::{doctrine_registry_wrapper, entity_metadata_factory, entity_search_util};
use crate::form::{
    as_autocomplete_field, autocomplete_choice_type, autocomplete_choice_type_extension,
    base_entity_autocomplete_type, wrapped_choice_type_autocompleter,
    wrapped_entity_type_autocompleter,
};
use crate::{autocomplete_results_executor, autocompleter_registry};

/// `AutocompleteExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\DependencyInjection\\AutocompleteExtension";

/// `MakeAutocompleteField::class`.
pub const MAKE_AUTOCOMPLETE_FIELD: &str = "Symfony\\UX\\Autocomplete\\Maker\\MakeAutocompleteField";

/// `AssetMapperInterface::class`.
const ASSET_MAPPER_INTERFACE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperInterface";

/// `EntityManagerInterface::class`.
const ENTITY_MANAGER_INTERFACE: &str = "Doctrine\\ORM\\EntityManagerInterface";

/// `Form::class`.
const FORM: &str = "Symfony\\Component\\Form\\Form";

/// `__DIR__.'/../../assets/dist'`: this crate's copy of the package's
/// built JavaScript.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `final class AutocompleteExtension extends Extension implements
/// PrependExtensionInterface`.
#[derive(Debug)]
pub struct AutocompleteExtension {
    base: Extension,
}

impl Default for AutocompleteExtension {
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

impl AutocompleteExtension {
    /// `new AutocompleteExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `registerBasicServices($container)`.
    fn register_basic_services(container: &mut ContainerBuilder) -> Result<()> {
        container.register_attribute_for_autoconfiguration(
            as_autocomplete_field::ENTITY_CLASS,
            Arc::new(|definition, _attribute, _reflector| {
                definition.add_tag(ENTITY_AUTOCOMPLETE_FIELD_TAG, PhpArray::new());
                Ok(())
            }),
        );
        container.register_attribute_for_autoconfiguration(
            as_autocomplete_field::CLASS,
            Arc::new(|definition, _attribute, _reflector| {
                definition.add_tag(AUTOCOMPLETE_FIELD_TAG, PhpArray::new());
                Ok(())
            }),
        );

        container
            .register(
                "ux.autocomplete.autocompleter_registry",
                Some(autocompleter_registry::CLASS),
            )?
            .set_arguments(php_array![AbstractArgument::new(
                "autocompleter service locator"
            )]);

        container
            .register(
                "ux.autocomplete.results_executor",
                Some(autocomplete_results_executor::CLASS),
            )?
            .set_arguments(php_array![
                Reference::with_behavior(
                    "ux.autocomplete.doctrine_registry_wrapper",
                    InvalidBehavior::Null
                ),
                Reference::new("property_accessor"),
                Reference::with_behavior("security.helper", InvalidBehavior::Null),
                Reference::with_behavior("translator", InvalidBehavior::Null),
            ]);

        for (id, class) in [
            (
                "ux.autocomplete.autocomplete_controller",
                autocomplete_controller::CLASS,
            ),
            (
                "ux.autocomplete.entity_autocomplete_controller",
                autocomplete_controller::ENTITY_CLASS,
            ),
        ] {
            container
                .register(id, Some(class))?
                .set_arguments(php_array![
                    Reference::new("ux.autocomplete.autocompleter_registry"),
                    Reference::new("ux.autocomplete.results_executor"),
                    Reference::new("router"),
                    Reference::new("ux.autocomplete.checksum_calculator"),
                ])
                .add_tag("controller.service_arguments", PhpArray::new());
        }

        container
            .register(
                "ux.autocomplete.make_autocomplete_field",
                Some(MAKE_AUTOCOMPLETE_FIELD),
            )?
            .set_arguments(php_array![Reference::with_behavior(
                "maker.doctrine_helper",
                InvalidBehavior::Ignore
            )])
            .add_tag("maker.command", PhpArray::new());

        container
            .register(
                "ux.autocomplete.checksum_calculator",
                Some(checksum_calculator::CLASS),
            )?
            .set_arguments(php_array!["%kernel.secret%"]);
        Ok(())
    }

    /// `registerDoctrineServices($container)`.
    fn register_doctrine_services(container: &mut ContainerBuilder) -> Result<()> {
        container
            .register(
                "ux.autocomplete.doctrine_registry_wrapper",
                Some(doctrine_registry_wrapper::CLASS),
            )?
            .set_arguments(php_array![Reference::with_behavior(
                "doctrine",
                InvalidBehavior::Ignore
            )]);

        container
            .register(
                "ux.autocomplete.entity_search_util",
                Some(entity_search_util::CLASS),
            )?
            .set_arguments(php_array![Reference::new(
                "ux.autocomplete.entity_metadata_factory"
            )]);

        container
            .register(
                "ux.autocomplete.entity_metadata_factory",
                Some(entity_metadata_factory::CLASS),
            )?
            .set_arguments(php_array![Reference::new(
                "ux.autocomplete.doctrine_registry_wrapper"
            )]);

        container
            .register(
                "ux.autocomplete.base_entity_type",
                Some(base_entity_autocomplete_type::CLASS),
            )?
            .set_arguments(php_array![Reference::new("router")])
            .add_tag("form.type", PhpArray::new());

        container
            .register(
                "ux.autocomplete.wrapped_entity_type_autocompleter",
                Some(wrapped_entity_type_autocompleter::CLASS),
            )?
            .set_abstract(true)
            .set_arguments(php_array![
                AbstractArgument::new("form type string"),
                Reference::new("form.factory"),
                Reference::new("ux.autocomplete.entity_metadata_factory"),
                Reference::new("property_accessor"),
                Reference::new("ux.autocomplete.entity_search_util"),
            ]);
        Ok(())
    }

    /// `registerFormServices($container)`.
    fn register_form_services(container: &mut ContainerBuilder) -> Result<()> {
        container
            .register(
                "ux.autocomplete.choice_type_extension",
                Some(autocomplete_choice_type_extension::CLASS),
            )?
            .set_arguments(php_array![
                Reference::new("ux.autocomplete.checksum_calculator"),
                Reference::with_behavior("translator", InvalidBehavior::Ignore),
            ])
            .add_tag("form.type_extension", PhpArray::new());

        container
            .register(
                "ux.autocomplete.autocomplete_choice_type",
                Some(autocomplete_choice_type::CLASS),
            )?
            .set_arguments(php_array![Reference::new("router")])
            .add_tag("form.type", PhpArray::new());

        container
            .register(
                "ux.autocomplete.wrapped_choice_type_autocompleter",
                Some(wrapped_choice_type_autocompleter::CLASS),
            )?
            .set_abstract(true)
            .set_arguments(php_array![
                AbstractArgument::new("form type string"),
                Reference::new("form.factory"),
            ]);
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

impl PrependExtensionInterface for AutocompleteExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        let bundles = container.get_parameter("kernel.bundles")?;

        if isset(&bundles, "TwigBundle").is_some() {
            container.prepend_extension_config(
                "twig",
                php_array![
                    "form_themes" => php_array!["@Autocomplete/autocomplete_form_theme.html.twig"]
                ],
            );
        }

        if Self::is_asset_mapper_available(container)? {
            container.prepend_extension_config(
                "framework",
                php_array![
                    "asset_mapper" => php_array![
                        "paths" => php_array![ASSETS_DIST => "@symfony/ux-autocomplete"],
                    ],
                ],
            );
        }
        Ok(())
    }
}

impl ExtensionInterface for AutocompleteExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, _configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        Self::register_basic_services(container)?;

        if container.will_be_available(
            "doctrine/orm",
            ENTITY_MANAGER_INTERFACE,
            &["doctrine/doctrine-bundle"],
        ) {
            Self::register_doctrine_services(container)?;
        }
        if container.will_be_available("symfony/form", FORM, &["symfony/framework-bundle"]) {
            Self::register_form_services(container)?;
        }
        Ok(())
    }

    /// `getAlias()`: `autocomplete`, by the naming convention.
    fn get_alias(&self) -> String {
        "autocomplete".to_owned()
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
}
