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

use php_value::{PhpArray, Thrown, Value};
use symfony_doctrine_bridge::form::choice_list::doctrine_choice_loader::DoctrineChoiceLoader;
use symfony_doctrine_bridge::form::choice_list::orm_query_builder_loader::{
    MakeQueryBuilder, OrmQueryBuilderLoader,
};
use symfony_doctrine_bridge::form::types::entity_type;
use symfony_doctrine_bridge::form::values::{ObjectManagerObject, QueryBuilderObject};
use symfony_form::choice_list::factory::cache::choice_loader::ChoiceLoader;
use symfony_form::choice_list::loader::choice_loader_interface::ChoiceLoaderRef;
use symfony_form::choice_list::loader::lazy_choice_loader::LazyChoiceLoader;
use symfony_form::choice_list::values::{choice_loader_of, choice_loader_value};
use symfony_form::exception::Error;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::exception::Error as OptionsError;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};
use symfony_property_access::property_path::PropertyPath;

use super::as_autocomplete_field::Kind;
use super::autocomplete_type_trait::resolve_autocomplete_url;
use super::field_value_choice_loader::FieldValueChoiceLoader;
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

/// `createFieldValueChoiceLoader($options, $loader)`: a loader that
/// queries the submitted values on the field read by `choice_value`, if
/// any, instead of loading all choices.
fn create_field_value_choice_loader(
    options: &OptionsResolver,
    loader: ChoiceLoaderRef,
) -> Result<ChoiceLoaderRef, OptionsError> {
    let is_doctrine_loader = loader
        .as_any()
        .downcast_ref::<ChoiceLoader>()
        .is_some_and(|loader| loader.get_option().as_any().is::<DoctrineChoiceLoader>());
    let field = match options.offset_get("choice_value")? {
        Value::String(path) => Some(path.to_string_lossy().into_owned()),
        Value::Object(object) => object
            .downcast_ref::<PropertyPath>()
            .map(ToString::to_string),
        _ => None,
    };
    let (true, Some(field)) = (is_doctrine_loader, field) else {
        return Ok(loader);
    };
    let Some(entity_manager) = ObjectManagerObject::entity_manager_of(&options.offset_get("em")?)
    else {
        return Ok(loader);
    };
    let class = options
        .offset_get("class")?
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if !entity_manager
        .get_class_metadata(&class)
        .map_err(thrown)?
        .read()
        .has_field(&field)
    {
        return Ok(loader);
    }

    let make: MakeQueryBuilder =
        match QueryBuilderObject::make_of(&options.offset_get("query_builder")?) {
            Some(make) => make,
            None => Arc::new(move || {
                entity_manager
                    .get_repository(&class)?
                    .create_query_builder("e", None)
            }),
        };

    // getEntitiesByIds() matches the values against the identifiers when the
    // query has a limit or an offset, which bound the number of choices
    // anyway
    let query_builder = make().map_err(thrown)?;
    if query_builder.get_max_results().is_some() || query_builder.get_first_result() > 0 {
        return Ok(loader);
    }

    Ok(Arc::new(FieldValueChoiceLoader::new(
        loader,
        Arc::new(OrmQueryBuilderLoader::new(make)),
        &field,
    )))
}

/// What Doctrine throws, as an option closure throws it.
fn thrown(thrown: Thrown) -> OptionsError {
    OptionsError::other(thrown.class, thrown.message)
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
        let choice_loader = DefaultValue::lazy_with_previous(|options, loader| {
            if loader.is_null() {
                return Ok(Value::Null);
            }
            let Some(loader) = choice_loader_of(&loader) else {
                return Ok(loader);
            };
            let loader = create_field_value_choice_loader(options, loader)?;
            Ok(choice_loader_value(Arc::new(LazyChoiceLoader::new(loader))))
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
