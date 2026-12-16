//! Port of `Symfony\UX\Autocomplete\Form\BaseEntityAutocompleteType`: the
//! parent of entity form types that use autocomplete.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/BaseEntityAutocompleteType.php

#![expect(
    clippy::disallowed_types,
    reason = "form choice loaders are shared as Arc"
)]

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_doctrine_bridge::form::types::entity_type;
use symfony_form::choice_list::loader::lazy_choice_loader::LazyChoiceLoader;
use symfony_form::choice_list::values::{choice_loader_of, choice_loader_value};
use symfony_form::exception::Error;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::exception::Error as OptionsError;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::as_autocomplete_field::Kind;
use super::autocomplete_type_trait::resolve_autocomplete_url;
use super::options_error;
use crate::url_generator::UrlGenerator;

/// `BaseEntityAutocompleteType::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Form\\BaseEntityAutocompleteType";

/// `final class BaseEntityAutocompleteType extends AbstractType`.
#[derive(Debug, Clone)]
pub struct BaseEntityAutocompleteType {
    url_generator: UrlGenerator,
}

impl BaseEntityAutocompleteType {
    /// `new BaseEntityAutocompleteType($urlGenerator)`.
    #[must_use]
    pub const fn new(url_generator: UrlGenerator) -> Self {
        Self { url_generator }
    }
}

impl FormTypeInterface for BaseEntityAutocompleteType {
    fn class(&self) -> &'static str {
        CLASS
    }

    /// `buildForm($builder, $options)`: the `autocomplete_url` attribute.
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let url = resolve_autocomplete_url(&self.url_generator, builder, options, Kind::Entity)?;
        builder.set_attribute("autocomplete_url", url)
    }

    /// `configureOptions($resolver)`.
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        // `static function (Options $options, $loader)`: the parent's
        // loader, made lazy.
        let choice_loader = DefaultValue::lazy_with_previous(|_options, loader| {
            if loader.is_null() {
                return Ok(Value::Null);
            }
            Ok(choice_loader_of(&loader).map_or(loader, |loader| {
                choice_loader_value(Arc::new(LazyChoiceLoader::new(loader)))
            }))
        });

        resolver
            .set_defaults([
                ("autocomplete", DefaultValue::Value(Value::Bool(true))),
                ("choice_loader", choice_loader),
                // the fields to search on, or null for all fields
                ("searchable_fields", DefaultValue::Value(Value::Null)),
                // a callable that overrides the search logic:
                // function(QueryBuilder $qb, string $query, EntityRepository $repository)
                ("filter_query", DefaultValue::Value(Value::Null)),
                // the string role required to view the results, or a
                // callable: function(Security $security): bool
                ("security", DefaultValue::Value(Value::Bool(false))),
                // the max number of results of the automatic endpoint
                ("max_results", DefaultValue::Value(Value::Int(10))),
                // extra attributes of each result: an array, or a callable
                // called with the entity
                ("additional_attributes", DefaultValue::Value(Value::Null)),
            ])
            .map_err(|e| options_error(&e))?;

        for (option, types) in [
            ("security", &["boolean", "string", "callable"][..]),
            ("max_results", &["int", "null"][..]),
            ("filter_query", &["callable", "null"][..]),
            ("additional_attributes", &["null", "callable", "array"][..]),
        ] {
            resolver
                .set_allowed_types(option, types)
                .map_err(|e| options_error(&e))?;
        }
        resolver
            .set_normalizer(
                "searchable_fields",
                OptionClosure::new(|options, searchable_fields| {
                    if !searchable_fields.is_null()
                        && !options.offset_get("filter_query")?.is_null()
                    {
                        return Err(OptionsError::other(
                            "Symfony\\Component\\Form\\Exception\\RuntimeException",
                            "Both the searchable_fields and filter_query options cannot be set.",
                        ));
                    }
                    Ok(searchable_fields)
                }),
            )
            .map_err(|e| options_error(&e))?;
        Ok(())
    }

    /// `getParent()`.
    fn get_parent(&self) -> Option<String> {
        Some(entity_type::CLASS.to_owned())
    }

    /// `getBlockPrefix()`.
    fn get_block_prefix(&self) -> String {
        "ux_entity_autocomplete".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
