//! Port of `Symfony\UX\Autocomplete\AutocompleteResultsExecutor`.
//!
//! It runs an autocompleter (after its `isGranted()` check) and, for an
//! entity autocompleter, pages its query and formats each entity, grouped
//! by `getGroupBy()` into option groups.
//!
//! The ORM is async: the executor runs its calls to the end at once
//! (`run_now()`), as the SQLite and PDO drivers finish when first polled.
//! It opens the connection before the query is built, because the query's
//! string literals are quoted by the open driver connection.
//! A `group_by` is a property path string or a `\Closure`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/AutocompleteResultsExecutor.php

#![expect(
    clippy::disallowed_types,
    reason = "the executor's services are shared (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::object::Closure;
use php_value::{Key, PhpArray, Thrown, Value};
use php2rust_doctrine_orm::exception::from_dbal;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::pagination::Paginator;
use symfony_property_access::{Class as AccessClass, PathArg, PropertyAccessorInterface};
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::{TranslatableInterface as _, TranslatorInterface};

use crate::autocomplete_results::AutocompleteResults;
use crate::autocompleter_interface::{Autocompleter, EntityAutocompleterInterface};
use crate::doctrine::doctrine_registry_wrapper::DoctrineRegistryWrapper;
use crate::security::SecurityHelper;

/// `AutocompleteResultsExecutor::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\AutocompleteResultsExecutor";

/// `Symfony\Component\Security\Core\Exception\AccessDeniedException`.
pub const ACCESS_DENIED_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\AccessDeniedException";

/// `Symfony\Component\HttpKernel\Exception\BadRequestHttpException`, which
/// the controller throws for an exception of this class.
pub const BAD_REQUEST_HTTP_EXCEPTION: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException";

/// `new BadRequestHttpException('The page is out of range.')`.
pub(crate) fn page_out_of_range() -> Thrown {
    Thrown::new(BAD_REQUEST_HTTP_EXCEPTION, "The page is out of range.", 0)
}

/// A `group_by` as a function of the entity.
type GroupByFn<'a> = Box<dyn Fn(&[Value]) -> Result<Value, Thrown> + 'a>;

/// `final class AutocompleteResultsExecutor`.
#[derive(Clone)]
pub struct AutocompleteResultsExecutor {
    manager_registry: Option<Arc<DoctrineRegistryWrapper>>,
    property_accessor: Option<Arc<dyn PropertyAccessorInterface + Send + Sync>>,
    security: Option<SecurityHelper>,
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl fmt::Debug for AutocompleteResultsExecutor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutocompleteResultsExecutor")
            .field("security", &self.security.is_some())
            .finish_non_exhaustive()
    }
}

impl AutocompleteResultsExecutor {
    /// `new AutocompleteResultsExecutor($managerRegistry,
    /// $propertyAccessor, $security, $translator)`.
    #[must_use]
    pub fn new(
        manager_registry: Option<Arc<DoctrineRegistryWrapper>>,
        property_accessor: Option<Arc<dyn PropertyAccessorInterface + Send + Sync>>,
        security: Option<SecurityHelper>,
        translator: Option<Arc<dyn TranslatorInterface>>,
    ) -> Self {
        Self {
            manager_registry,
            property_accessor,
            security,
            translator,
        }
    }

    /// `fetchResults($autocompleter, $query, $page)`.
    ///
    /// # Errors
    ///
    /// An `AccessDeniedException` when the autocompleter denies access, a
    /// `LogicException` for an entity autocompleter without Doctrine, an
    /// `InvalidArgumentException` for a `group_by` that is not callable, a
    /// `BadRequestHttpException` for a page that is out of range,
    /// and what the autocompleter or the ORM throws.
    pub fn fetch_results(
        &self,
        autocompleter: &Autocompleter,
        query: &str,
        page: i64,
    ) -> Result<AutocompleteResults, Thrown> {
        if let Some(security) = &self.security
            && !autocompleter.is_granted(security)?
        {
            return Err(Thrown::new(
                ACCESS_DENIED_EXCEPTION,
                "Access denied from autocompleter class.",
                403,
            ));
        }

        match autocompleter {
            Autocompleter::Generic(autocompleter) => autocompleter.fetch_results(query, page),
            Autocompleter::Entity(autocompleter) => {
                self.fetch_entity_results(autocompleter.as_ref(), query, page)
            }
        }
    }

    /// `fetchEntityResults($autocompleter, $query, $page)`.
    fn fetch_entity_results(
        &self,
        autocompleter: &dyn EntityAutocompleterInterface,
        query: &str,
        page: i64,
    ) -> Result<AutocompleteResults, Thrown> {
        let Some(manager_registry) = &self.manager_registry else {
            return Err(Thrown::new(
                "LogicException",
                "Doctrine must be installed to use EntityAutocompleterInterface.",
                0,
            ));
        };

        let repository = manager_registry.get_repository(&autocompleter.get_entity_class()?)?;
        // The DQL's string literals (`ESCAPE '\\'`) are quoted by the
        // driver connection, which PHP opens on first use: open it first.
        let entity_manager = repository.get_entity_manager()?;
        run_now(async {
            entity_manager
                .get_connection()
                .connect()
                .await
                .map(|_| ())
                .map_err(|e| from_dbal(&e))
        })?;
        let mut query_builder = autocompleter.create_filtered_query_builder(&repository, query)?;

        // if no max is set, set one
        if query_builder.get_max_results().unwrap_or(0) == 0 {
            query_builder.set_max_results(Some(10))?;
        }
        let max_results = query_builder.get_max_results().unwrap_or(10);

        let page = page.max(1);

        let first_result = (page - 1)
            .checked_mul(max_results)
            .ok_or_else(page_out_of_range)?;
        query_builder.set_first_result(Some(first_result));

        let paginator = Paginator::from_query_builder(&query_builder, true)?;

        let count = run_now(paginator.count())?;
        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            reason = "PHP's (int) ceil($count / $max)"
        )]
        let nb_pages = (count as f64 / max_results as f64).ceil() as i64;
        let has_next_page = page < nb_pages;

        let entities: Vec<Value> = run_now(paginator.get_iterator())?
            .values()
            .cloned()
            .collect();

        let group_by = autocompleter.get_group_by()?;
        if group_by.is_null() {
            let results = entities
                .iter()
                .map(|entity| format_result(autocompleter, entity))
                .collect::<Result<_, _>>()?;

            return Ok(AutocompleteResults::new(results, has_next_page, Vec::new()));
        }

        let group_by = self.group_by_callable(&group_by)?;

        let translation_domain = autocompleter
            .get_translation_domain()
            .transpose()?
            .unwrap_or(Value::Null);

        let mut optgroups = PhpArray::new();
        let mut results = Vec::with_capacity(entities.len());

        for entity in &entities {
            let mut result = format_result(autocompleter, entity)?;

            let value = result.get(&Key::from("value")).cloned().unwrap_or_default();
            let text = result.get(&Key::from("text")).cloned().unwrap_or_default();
            let group_labels = group_by(&[entity.clone(), value, text])?;

            if !group_labels.is_null() {
                let group_labels = match group_labels {
                    Value::Array(labels) => labels.values().cloned().collect(),
                    label => vec![label],
                };
                let mut group_values = PhpArray::new();

                for group_label in &group_labels {
                    let label = self.translate_group_label(group_label, &translation_domain)?;
                    // the value ties the results to their optgroup: keep the untranslated
                    // one whenever it is available, so that it does not depend on the locale
                    let value = if TranslatableMessage::of(group_label).is_some() {
                        label.clone()
                    } else {
                        string(group_label)?
                    };

                    // a new list always has a next index
                    let _ = group_values.push(Value::from(value.as_str()));
                    let key = Key::from(value.as_str());
                    if optgroups.get(&key).is_none_or(Value::is_null) {
                        let mut group = PhpArray::new();
                        group.insert("value", Value::from(value.as_str()));
                        group.insert("label", Value::from(label.as_str()));
                        optgroups.insert(key, Value::Array(group));
                    }
                }

                result.insert("group_by", Value::Array(group_values));
            }

            results.push(result);
        }

        let optgroups = optgroups
            .values()
            .filter_map(Value::as_array)
            .cloned()
            .collect();

        Ok(AutocompleteResults::new(results, has_next_page, optgroups))
    }

    /// The `group_by` as a function: a string is a property path, read
    /// with the property accessor (`null` when a value on the path is not
    /// an object or array).
    fn group_by_callable(&self, group_by: &Value) -> Result<GroupByFn<'_>, Thrown> {
        if let Value::String(path) = &group_by {
            let path = path.to_string_lossy().into_owned();
            let accessor = self.property_accessor.clone();
            return Ok(Box::new(move |arguments: &[Value]| {
                let choice = arguments.first().cloned().unwrap_or_default();
                let Some(accessor) = &accessor else {
                    return Err(Thrown::new(
                        "Error",
                        "Call to a member function getValue() on null",
                        0,
                    ));
                };
                match accessor.get_value(&choice, PathArg::String(&path)) {
                    Ok(value) => Ok(value),
                    Err(error) if error.class == AccessClass::UnexpectedType => Ok(Value::Null),
                    Err(error) => Err(error.to_thrown()),
                }
            }));
        }

        if let Some(closure) = group_by
            .as_object()
            .and_then(|object| object.downcast_ref::<Closure>())
            .cloned()
        {
            return Ok(Box::new(move |arguments: &[Value]| closure.call(arguments)));
        }

        Err(Thrown::new(
            "InvalidArgumentException",
            format!(
                "Option \"group_by\" must be callable, \"{}\" given.",
                group_by.debug_type()
            ),
            0,
        ))
    }

    /// `translateGroupLabel($groupLabel, $translationDomain)`.
    fn translate_group_label(
        &self,
        group_label: &Value,
        translation_domain: &Value,
    ) -> Result<String, Thrown> {
        let Some(translator) = &self.translator else {
            return string(group_label);
        };
        if matches!(translation_domain, Value::Bool(false)) {
            return string(group_label);
        }

        if let Some(message) = TranslatableMessage::of(group_label) {
            return Ok(message
                .trans(translator.as_ref(), None)?
                .to_string_lossy()
                .into_owned());
        }

        let domain = match translation_domain {
            Value::Null => None,
            domain => Some(string(domain)?),
        };
        Ok(translator
            .trans(
                Some(string(group_label)?.as_bytes()),
                &PhpArray::new(),
                domain.as_deref(),
                None,
            )?
            .to_string_lossy()
            .into_owned())
    }
}

/// `(string) $value`.
fn string(value: &Value) -> Result<String, Thrown> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| {
            Thrown::new(
                "Error",
                format!(
                    "Object of class {} could not be converted to string",
                    value.debug_type()
                ),
                0,
            )
        })
}

/// `formatResult($autocompleter, $entity)`: the attributes, then `value`
/// and `text`.
fn format_result(
    autocompleter: &dyn EntityAutocompleterInterface,
    entity: &Value,
) -> Result<PhpArray, Thrown> {
    let mut result = autocompleter.get_attributes(entity)?;
    result.insert("value", autocompleter.get_value(entity)?);
    result.insert(
        "text",
        Value::from(autocompleter.get_label(entity)?.as_str()),
    );
    Ok(result)
}
