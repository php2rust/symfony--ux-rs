//! Port of `Symfony\UX\Autocomplete\Form\WrappedEntityTypeAutocompleter`:
//! the autocompleter of an entity form type, from the form's options.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Form/WrappedEntityTypeAutocompleter.php

#![expect(
    clippy::disallowed_types,
    reason = "the repository and the services are shared as Arc"
)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::{fmt, slice};

use php_value::object::GenericObject;
use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use symfony_doctrine_bridge::form::values::{EntityRepositoryObject, QueryBuilderObject};
use symfony_form::callable::Callable;
use symfony_form::choice_list::factory::cache::choice_label::ChoiceLabel;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_property_access::property_path::PropertyPath;
use symfony_property_access::{PathArg, PropertyAccessorInterface};

use super::wrapped_autocompleter_trait::WrappedForm;
use crate::autocompleter_interface::EntityAutocompleterInterface;
use crate::doctrine::entity_metadata::{CLASS as ENTITY_METADATA, EntityMetadata};
use crate::doctrine::entity_metadata_factory::EntityMetadataFactory;
use crate::doctrine::entity_search_util::EntitySearchUtil;
use crate::security::SecurityHelper;

/// `WrappedEntityTypeAutocompleter::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Form\\WrappedEntityTypeAutocompleter";

/// A property accessor service.
pub type SharedPropertyAccessor = Arc<dyn PropertyAccessorInterface + Send + Sync>;

/// `final class WrappedEntityTypeAutocompleter implements
/// OptionsAwareEntityAutocompleterInterface, ResetInterface`.
pub struct WrappedEntityTypeAutocompleter {
    wrapped: WrappedForm,
    metadata_factory: EntityMetadataFactory,
    property_accessor: SharedPropertyAccessor,
    entity_search_util: EntitySearchUtil,
    entity_metadata: OnceLock<EntityMetadata>,
}

impl fmt::Debug for WrappedEntityTypeAutocompleter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WrappedEntityTypeAutocompleter")
            .field("wrapped", &self.wrapped)
            .finish_non_exhaustive()
    }
}

impl WrappedEntityTypeAutocompleter {
    /// `new WrappedEntityTypeAutocompleter($formType, $formFactory,
    /// $metadataFactory, $propertyAccessor, $entitySearchUtil)`.
    #[must_use]
    pub fn new(
        form_type: &str,
        form_factory: FormFactoryRef,
        metadata_factory: EntityMetadataFactory,
        property_accessor: SharedPropertyAccessor,
        entity_search_util: EntitySearchUtil,
    ) -> Self {
        Self {
            wrapped: WrappedForm::new(form_type, form_factory),
            metadata_factory,
            property_accessor,
            entity_search_util,
            entity_metadata: OnceLock::new(),
        }
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.wrapped.reset();
    }

    /// `getFormOption($name)`: `$options[$name] ?? null`.
    fn get_form_option(&self, name: &str) -> Result<Value, Thrown> {
        Ok(self
            .wrapped
            .get_form()?
            .get_config()
            .get_options()
            .get(&Key::from(name))
            .cloned()
            .unwrap_or(Value::Null))
    }

    /// `getEntityMetadata()`.
    fn get_entity_metadata(&self) -> Result<&EntityMetadata, Thrown> {
        if let Some(metadata) = self.entity_metadata.get() {
            return Ok(metadata);
        }
        let metadata = self.metadata_factory.create(&self.get_entity_class()?)?;
        Ok(self.entity_metadata.get_or_init(|| metadata))
    }

    /// `$this->propertyAccessor->getValue($entity, $path)` for a string or
    /// a `PropertyPathInterface` option; `None` for any other value.
    fn property_value(&self, entity: &Value, path: &Value) -> Option<Result<Value, Thrown>> {
        let value = if let Value::String(path) = path {
            self.property_accessor
                .get_value(entity, PathArg::String(&path.to_string_lossy()))
        } else {
            let object = path.as_object()?;
            let path = object.downcast_ref::<PropertyPath>()?;
            self.property_accessor
                .get_value(entity, PathArg::Path(path))
        };
        Some(value.map_err(|e| e.to_thrown()))
    }
}

/// A value coerced to the `string` return type of `method`.
fn string_return(method: &str, value: &Value) -> Result<String, Thrown> {
    value
        .to_php_string_or_stringable()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::{method}(): Return value must be of type string, {} returned",
                    value.debug_type()
                ),
                0,
            )
        })
}

impl EntityAutocompleterInterface for WrappedEntityTypeAutocompleter {
    fn get_entity_class(&self) -> Result<String, Thrown> {
        string_return("getEntityClass", &self.get_form_option("class")?)
    }

    fn create_filtered_query_builder(
        &self,
        repository: &Arc<EntityRepository>,
        query: &str,
    ) -> Result<QueryBuilder, Thrown> {
        let query_builder = self.get_form_option("query_builder")?;
        let mut query_builder = match QueryBuilderObject::make_of(&query_builder) {
            Some(make) if query_builder.is_truthy() => make()?,
            _ => repository.create_query_builder("entity", None)?,
        };

        let filter_query = self
            .wrapped
            .get_form()?
            .get_config()
            .get_option("filter_query", Value::Null);
        if let Some(filter_query) = Callable::from_value(&filter_query) {
            let builder = FilterQueryBuilder::value(query_builder);
            let repository_value = EntityRepositoryObject::value(
                repository.get_entity_manager()?,
                repository.get_class_name(),
            );
            filter_query
                .call(&[builder.clone(), Value::from(query), repository_value])
                .map_err(|e| e.to_thrown())?;
            return FilterQueryBuilder::take(&builder);
        }

        // apply the max results limit (null for none)
        let max_results = match self
            .wrapped
            .get_form()?
            .get_config()
            .get_option("max_results", Value::Null)
        {
            Value::Int(max_results) => Some(max_results),
            _ => None,
        };
        query_builder.set_max_results(max_results)?;

        // no filter without a query
        if query.is_empty() || query == "0" {
            return Ok(query_builder);
        }

        let searchable_fields = match self
            .wrapped
            .get_form()?
            .get_config()
            .get_option("searchable_fields", Value::Null)
        {
            Value::Array(fields) => Some(
                fields
                    .values()
                    .map(|field| {
                        field
                            .to_php_string()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        };
        self.entity_search_util.add_search_clause(
            &mut query_builder,
            query,
            &self.get_entity_class()?,
            searchable_fields.as_deref(),
        )?;
        Ok(query_builder)
    }

    fn get_label(&self, entity: &Value) -> Result<String, Thrown> {
        let mut choice_label = self.get_form_option("choice_label")?;

        if choice_label.is_null() {
            return string_return("getLabel", entity);
        }

        if let Some(label) = self.property_value(entity, &choice_label) {
            return string_return("getLabel", &label?);
        }

        if let Some(option) = ChoiceLabel::option_of(&choice_label) {
            choice_label = option;
        }

        // 0 as the "index": it should not matter
        let value = self.get_value(entity)?;
        let label = Callable::from_value(&choice_label)
            .ok_or_else(|| {
                Thrown::new(
                    "Error",
                    format!(
                        "Value of type {} is not callable",
                        choice_label.debug_type()
                    ),
                    0,
                )
            })?
            .call(&[entity.clone(), Value::Int(0), value])
            .map_err(|e| e.to_thrown())?;
        string_return("getLabel", &label)
    }

    fn get_value(&self, entity: &Value) -> Result<Value, Thrown> {
        let choice_value = self.get_form_option("choice_value")?;

        if let Some(value) = self.property_value(entity, &choice_value) {
            return string_return("getValue", &value?).map(|s| Value::from(s.as_str()));
        }

        if let Some(callable) = Callable::from_value(&choice_value) {
            let value = callable
                .call(slice::from_ref(entity))
                .map_err(|e| e.to_thrown())?;
            return string_return("getValue", &value).map(|s| Value::from(s.as_str()));
        }

        let Some(object) = entity.as_object() else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "{}::getIdValue(): Argument #1 ($entity) must be of type object, {} given",
                    ENTITY_METADATA,
                    entity.debug_type()
                ),
                0,
            ));
        };
        Ok(Value::String(
            self.get_entity_metadata()?.get_id_value(object)?,
        ))
    }

    fn get_attributes(&self, entity: &Value) -> Result<PhpArray, Thrown> {
        let attributes_option = self.get_form_option("additional_attributes")?;
        match &attributes_option {
            Value::Null => return Ok(PhpArray::new()),
            Value::Array(attributes) => return Ok(attributes.clone()),
            _ => {}
        }
        if let Some(callable) = Callable::from_value(&attributes_option) {
            return match callable
                .call(slice::from_ref(entity))
                .map_err(|e| e.to_thrown())?
            {
                Value::Array(attributes) => Ok(attributes),
                other => Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::getAttributes(): Return value must be of type array, {} returned",
                        other.debug_type()
                    ),
                    0,
                )),
            };
        }
        Err(Thrown::new(
            "InvalidArgumentException",
            "The \"additional_attributes\" option must be either an array or a callable.",
            0,
        ))
    }

    fn is_granted(&self, security: &SecurityHelper) -> Result<bool, Thrown> {
        // `$this` as the subject: a stand-in object of this class.
        let subject = Value::new_object(GenericObject::new(CLASS, PhpArray::new()));
        self.wrapped.is_granted(security, &subject)
    }

    fn get_group_by(&self) -> Result<Value, Thrown> {
        self.get_form_option("group_by")
    }

    /// `getTranslationDomain()`: the `choice_translation_domain` option
    /// (normalized to the form's `translation_domain` when true, to
    /// false when translation is off).
    fn get_translation_domain(&self) -> Option<Result<Value, Thrown>> {
        Some(self.get_form_option("choice_translation_domain"))
    }

    fn is_options_aware(&self) -> bool {
        true
    }

    fn set_options(&self, options: PhpArray) -> Option<Result<(), Thrown>> {
        Some(self.wrapped.set_options(options))
    }
}

/// The `QueryBuilder` a `filter_query` callable receives.
///
/// The callable changes it in place (as PHP passes objects by handle),
/// then the autocompleter takes it back. The builder is not `Send`, so
/// the object holds a key to this thread's slot of it.
#[derive(Debug)]
pub struct FilterQueryBuilder {
    id: u64,
}

thread_local! {
    /// The builders of the live `FilterQueryBuilder` objects, by id.
    static BUILDERS: RefCell<HashMap<u64, QueryBuilder>> = RefCell::new(HashMap::new());
}

/// The next `FilterQueryBuilder` id.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl FilterQueryBuilder {
    /// The builder as a PHP object.
    #[must_use]
    pub fn value(query_builder: QueryBuilder) -> Value {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        BUILDERS.with(|builders| builders.borrow_mut().insert(id, query_builder));
        Value::new_object(Self { id })
    }

    /// Runs `f` on the builder of a `filter_query` argument; `None` for
    /// another value.
    pub fn with<R>(value: &Value, f: impl FnOnce(&mut QueryBuilder) -> R) -> Option<R> {
        let id = value.as_object()?.downcast_ref::<Self>()?.id;
        BUILDERS.with(|builders| builders.borrow_mut().get_mut(&id).map(f))
    }

    /// Takes the builder back out of the object.
    fn take(value: &Value) -> Result<QueryBuilder, Thrown> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .and_then(|this| BUILDERS.with(|builders| builders.borrow_mut().remove(&this.id)))
            .ok_or_else(|| Thrown::new("LogicException", "The query builder is gone.", 0))
    }
}

impl PhpObject for FilterQueryBuilder {
    fn class(&self) -> &'static str {
        "Doctrine\\ORM\\QueryBuilder"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}
