//! Port of `Symfony\UX\Autocomplete\Form\AutocompleteChoiceType`: the
//! parent of choice form types that use autocomplete (the non-Doctrine
//! `BaseEntityAutocompleteType`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/AutocompleteChoiceType.php

use std::any::Any;

use php_value::{PhpArray, Value};
use symfony_form::exception::Error;
use symfony_form::extension::core::types::choice_type;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::as_autocomplete_field::Kind;
use super::autocomplete_type_trait::resolve_autocomplete_url;
use super::options_error;
use crate::url_generator::UrlGenerator;

/// `AutocompleteChoiceType::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Form\\AutocompleteChoiceType";

/// `final class AutocompleteChoiceType extends AbstractType`.
#[derive(Debug, Clone)]
pub struct AutocompleteChoiceType {
    url_generator: UrlGenerator,
}

impl AutocompleteChoiceType {
    /// `new AutocompleteChoiceType($urlGenerator)`.
    #[must_use]
    pub const fn new(url_generator: UrlGenerator) -> Self {
        Self { url_generator }
    }
}

impl FormTypeInterface for AutocompleteChoiceType {
    fn class(&self) -> &'static str {
        CLASS
    }

    /// `buildForm($builder, $options)`: the `autocomplete_url` attribute.
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let url = resolve_autocomplete_url(&self.url_generator, builder, options, Kind::Choice)?;
        builder.set_attribute("autocomplete_url", url)
    }

    /// `configureOptions($resolver)`.
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                ("autocomplete", DefaultValue::Value(Value::Bool(true))),
                // the string role required to view the results, or a
                // callable: function(Security $security): bool
                ("security", DefaultValue::Value(Value::Bool(false))),
                // the max number of results of the automatic endpoint
                ("max_results", DefaultValue::Value(Value::Int(10))),
            ])
            .map_err(|e| options_error(&e))?;
        resolver
            .set_allowed_types("security", ["boolean", "string", "callable"])
            .map_err(|e| options_error(&e))?;
        resolver
            .set_allowed_types("max_results", ["int", "null"])
            .map_err(|e| options_error(&e))?;
        Ok(())
    }

    /// `getParent()`.
    fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    /// `getBlockPrefix()`.
    fn get_block_prefix(&self) -> String {
        "ux_autocomplete_choice".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
