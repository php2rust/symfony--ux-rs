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
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::{fmt, slice};

use php_value::filter::{FILTER_VALIDATE_INT, filter_var};
use php_value::object::GenericObject;
use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::WrapperParameterType;
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::query::expr::OrderBy;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use symfony_doctrine_bridge::form::values::{
    EntityRepositoryObject, ObjectManagerObject, QueryBuilderObject,
};
use symfony_form::callable::Callable;
use symfony_form::choice_list::factory::cache::choice_label::ChoiceLabel;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_property_access::property_path::PropertyPath;
use symfony_property_access::{PathArg, PropertyAccessorInterface};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{ulid, uuid};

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
/// OptionsAwareEntityAutocompleterInterface,
/// ExcludedValuesAwareAutocompleterInterface, ResetInterface`.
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

/// The clauses of the options and of the excluded values.
impl WrappedEntityTypeAutocompleter {
    /// `orderPreferredChoicesFirst($queryBuilder)`.
    fn order_preferred_choices_first(
        &self,
        query_builder: &mut QueryBuilder,
    ) -> Result<(), Thrown> {
        let preferred_choices = self.get_form_option("preferred_choices")?;

        // a callable or a property path cannot be translated into the query
        if Callable::from_value(&preferred_choices).is_some() {
            return Ok(());
        }
        let choices: Vec<Value> = match &preferred_choices {
            Value::Array(choices) => choices.values().cloned().collect(),
            Value::Object(object) => match object.traverse() {
                Some(choices) => choices?.into_iter().map(|(_, choice)| choice).collect(),
                None => return Ok(()),
            },
            _ => return Ok(()),
        };

        let entity_class = self.get_entity_class()?;
        let preferred_choices: Vec<Value> = choices
            .into_iter()
            .filter(|choice| {
                choice
                    .as_object()
                    .is_some_and(|object| object.instance_of(&entity_class))
            })
            .collect();

        if preferred_choices.is_empty() {
            return Ok(());
        }

        let root_alias = root_alias(query_builder)?;
        let mut when_clauses = String::new();
        let count = preferred_choices.len();

        for (position, preferred_choice) in preferred_choices.into_iter().enumerate() {
            // A string takes all text.
            let _ = write!(
                when_clauses,
                " WHEN {root_alias} = :ux_autocomplete_preferred_choice_{position} THEN {position}"
            );
            query_builder.set_parameter(
                format!("ux_autocomplete_preferred_choice_{position}"),
                preferred_choice,
                None,
            );
        }

        let order_by = query_builder.get_dql_part("orderBy");

        query_builder
            .add_select(vec![Value::from(format!(
                "CASE{when_clauses} ELSE {count} END AS HIDDEN ux_autocomplete_preferred_choices_order"
            ))])?
            .order_by("ux_autocomplete_preferred_choices_order", None)?;

        if let Value::Array(order_by) = order_by {
            for part in order_by.values() {
                if let Some(part) = part
                    .as_object()
                    .and_then(|object| object.downcast_ref::<OrderBy>())
                {
                    query_builder.add_order_by(part.clone(), None)?;
                }
            }
        }

        Ok(())
    }

    /// `addChoicesClause($queryBuilder)`: restricts the results to the
    /// "choices" of the field, which the form accepts.
    fn add_choices_clause(&self, query_builder: &mut QueryBuilder) -> Result<(), Thrown> {
        if !self.get_form_option("choice_filter")?.is_null() {
            return Err(Thrown::new(
                "LogicException",
                format!(
                    "The \"choice_filter\" option of the \"{}\" field cannot be applied by the autocomplete endpoint: use the \"query_builder\" or the \"filter_query\" option instead.",
                    self.wrapped.form_type()
                ),
                0,
            ));
        }

        let Value::Array(choices) = self.get_form_option("choices")? else {
            return Ok(());
        };
        let mut entities = PhpArray::new();
        leaves(&choices, &mut entities);

        let root_alias = root_alias(query_builder)?;
        query_builder
            .and_where(vec![Value::from(format!(
                "{root_alias} IN (:ux_autocomplete_choices)"
            ))])?
            .set_parameter("ux_autocomplete_choices", Value::Array(entities), None);
        Ok(())
    }

    /// `addExcludedValuesClause($queryBuilder)`: excludes the entities
    /// whose value (see `getValue()`) is one of the excluded values.
    ///
    /// This is skipped when the value cannot be mapped to a single field
    /// (e.g. a `choice_value` callback or a composite identifier).
    fn add_excluded_values_clause(&self, query_builder: &mut QueryBuilder) -> Result<(), Thrown> {
        let excluded_values = self.wrapped.excluded_values();
        if excluded_values.is_empty() {
            return Ok(());
        }
        let Some(field) = self.get_value_field()? else {
            return Ok(());
        };

        let data_type = self.get_entity_metadata()?.get_property_data_type(&field)?;
        let values: Vec<Value> = excluded_values
            .iter()
            .filter_map(|value| normalize_excluded_value(value, &data_type))
            .collect();

        if values.is_empty() {
            return Ok(());
        }

        let mut parameters = Vec::with_capacity(values.len());
        for (i, value) in values.into_iter().enumerate() {
            parameters.push(format!(":ux_autocomplete_excluded_{i}"));
            query_builder.set_parameter(
                format!("ux_autocomplete_excluded_{i}"),
                value,
                Some(WrapperParameterType::from(data_type.as_str())),
            );
        }

        let root_alias = root_alias(query_builder)?;
        query_builder.and_where(vec![Value::from(format!(
            "{root_alias}.{field} NOT IN ({})",
            parameters.join(", ")
        ))])?;
        Ok(())
    }

    /// `getValueField()`.
    fn get_value_field(&self) -> Result<Option<String>, Thrown> {
        let choice_value = self.get_form_option("choice_value")?;

        let path = match &choice_value {
            Value::String(path) => Some(path.to_string_lossy().into_owned()),
            Value::Object(object) if object.instance_of("Closure") => return Ok(None),
            Value::Object(object) => object
                .downcast_ref::<PropertyPath>()
                .map(ToString::to_string),
            _ => None,
        };
        let metadata = self.get_entity_metadata()?;
        if let Some(path) = path {
            return Ok(metadata.has_field(&path).then_some(path));
        }

        let mut identifier_fields = metadata.get_identifier_field_names();
        if identifier_fields.len() != 1 {
            return Ok(None);
        }
        Ok(identifier_fields
            .pop()
            .filter(|field| metadata.has_field(field)))
    }
}

/// `$queryBuilder->getRootAliases()[0]` (null, so "", without one).
fn root_alias(query_builder: &QueryBuilder) -> Result<String, Thrown> {
    Ok(query_builder
        .get_root_aliases()?
        .into_iter()
        .next()
        .unwrap_or_default())
}

/// `array_walk_recursive()`: adds the values of `choices` that are not
/// arrays to `entities`.
fn leaves(choices: &PhpArray, entities: &mut PhpArray) {
    for choice in choices.values() {
        if let Value::Array(group) = choice {
            leaves(group, entities);
        } else {
            // a new list always has a next index
            let _ = entities.push(choice.clone());
        }
    }
}

/// `normalizeExcludedValue($value, $type)`: `None` for values that cannot
/// be compared with the field, so they are ignored.
fn normalize_excluded_value(value: &PhpString, data_type: &str) -> Option<Value> {
    match data_type {
        "smallint" | "integer" | "bigint" => filter_var(
            &Value::String(value.clone()),
            FILTER_VALIDATE_INT,
            &Value::Null,
        )
        .ok()
        .filter(|int| matches!(int, Value::Int(_))),
        "string" | "ascii_string" | "text" => Some(Value::String(value.clone())),
        "guid" => is_guid(value.as_bytes()).then(|| Value::String(value.clone())),
        "uuid" => uuid::Uuid::is_valid(value.as_bytes(), uuid::FORMAT_ALL)
            .then(|| uuid::Uuid::from_string(value.as_bytes()).ok())
            .flatten()
            .map(|uuid| UidValue::value(Uid::Uuid(uuid))),
        "ulid" => ulid::Ulid::is_valid(value.as_bytes(), ulid::FORMAT_BASE_32)
            .then(|| ulid::Ulid::from_string(value.as_bytes()).ok())
            .flatten()
            .map(|ulid| UidValue::value(Uid::Ulid(ulid))),
        _ => None,
    }
}

/// `/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i`: the
/// `$` also matches before a last newline.
fn is_guid(value: &[u8]) -> bool {
    let value = value.strip_suffix(b"\n").unwrap_or(value);
    let groups: Vec<&[u8]> = value.split(|&c| c == b'-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(group, length)| group.len() == length && group.iter().all(u8::is_ascii_hexdigit))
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
        _repository: &Arc<EntityRepository>,
        query: &str,
    ) -> Result<QueryBuilder, Thrown> {
        // the "em" option of the field can name another entity manager than
        // the default one of the class
        let entity_manager = self.get_form_option("em")?;
        let repository = ObjectManagerObject::entity_manager_of(&entity_manager)
            .ok_or_else(|| {
                Thrown::new(
                    "TypeError",
                    format!(
                        "The \"em\" option must be an entity manager, {} given",
                        entity_manager.debug_type()
                    ),
                    0,
                )
            })?
            .get_repository(&self.get_entity_class()?)?;
        let query_builder = self.get_form_option("query_builder")?;
        let mut query_builder = match QueryBuilderObject::make_of(&query_builder) {
            Some(make) if query_builder.is_truthy() => make()?,
            _ => repository.create_query_builder("entity", None)?,
        };
        self.add_choices_clause(&mut query_builder)?;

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
            let mut query_builder = FilterQueryBuilder::take(&builder)?;
            self.add_excluded_values_clause(&mut query_builder)?;
            self.order_preferred_choices_first(&mut query_builder)?;
            return Ok(query_builder);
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

        self.add_excluded_values_clause(&mut query_builder)?;

        // no filter without a query
        if query.is_empty() || query == "0" {
            self.order_preferred_choices_first(&mut query_builder)?;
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
        self.order_preferred_choices_first(&mut query_builder)?;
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

    fn is_excluded_values_aware(&self) -> bool {
        true
    }

    fn set_excluded_values(&self, values: Vec<PhpString>) {
        self.wrapped.set_excluded_values(values);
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
