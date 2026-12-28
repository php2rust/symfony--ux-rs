//! The fixture autocompleters and their constructors.
//!
//! Upstream: symfony/ux-autocomplete tests/Fixtures/Autocompleter/CustomProductAutocompleter.php tests/Fixtures/Autocompleter/CustomGroupByProductAutocompleter.php tests/Fixtures/Autocompleter/CustomGroupByTranslatedProductAutocompleter.php tests/Fixtures/Autocompleter/CustomAttributesProductAutocompleter.php tests/Fixtures/Autocompleter/ExcludedValuesProductAutocompleter.php tests/Fixtures/Autocompleter/InMemoryColorAutocompleter.php

#![expect(
    clippy::disallowed_types,
    reason = "autocompleters are services, shared (Arc) as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind, Result as DiResult};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_ux_autocomplete::AutocompleteResults;
use symfony_ux_autocomplete::autocompleter_interface::{
    Autocompleter, AutocompleterInterface, EntityAutocompleterInterface,
};
use symfony_ux_autocomplete::dependency_injection::service_objects::{
    AutocompleterObject, entity_search_util_of,
};
use symfony_ux_autocomplete::doctrine::entity_search_util::EntitySearchUtil;
use symfony_ux_autocomplete::security::SecurityHelper;

use super::entity::{PRODUCT, call};
use super::{
    CUSTOM_ATTRIBUTES_PRODUCT_AUTOCOMPLETER, CUSTOM_GROUP_BY_PRODUCT_AUTOCOMPLETER,
    CUSTOM_GROUP_BY_TRANSLATED_PRODUCT_AUTOCOMPLETER, CUSTOM_PRODUCT_AUTOCOMPLETER,
    EXCLUDED_VALUES_PRODUCT_AUTOCOMPLETER, IN_MEMORY_COLOR_AUTOCOMPLETER,
};

/// Which of the `CustomProductAutocompleter` classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Variant {
    Plain,
    /// `CustomGroupByProductAutocompleter`.
    GroupBy,
    /// `CustomGroupByTranslatedProductAutocompleter`.
    GroupByTranslated,
    /// `CustomAttributesProductAutocompleter`.
    Attributes,
}

/// `CustomProductAutocompleter` and its subclasses.
#[derive(Debug)]
struct CustomProductAutocompleter {
    variant: Variant,
    request_stack: RequestStack,
    entity_search_util: EntitySearchUtil,
}

/// `$this->requestStack->getCurrentRequest()?->query->get('enforce_test_security')`.
fn enforce_test_security(request_stack: &RequestStack) -> Result<bool, Thrown> {
    let Some(request) = request_stack.get_current_request() else {
        return Ok(false);
    };
    request
        .with(|request| {
            request
                .query()
                .get("enforce_test_security", Value::Null)
                .map(|v| v.is_truthy())
        })
        .map_err(|e| Thrown::new(e.class().name(), e.message().clone(), 0))
}

/// The `isGranted()` of the fixtures: `ROLE_USER` when the request asks
/// for it.
pub fn is_granted_unless_test_security(
    request_stack: &RequestStack,
    security: &SecurityHelper,
) -> Result<bool, Thrown> {
    if enforce_test_security(request_stack)? {
        return security.is_granted(&Value::from("ROLE_USER"), &Value::Null);
    }
    Ok(true)
}

impl EntityAutocompleterInterface for CustomProductAutocompleter {
    fn get_entity_class(&self) -> Result<String, Thrown> {
        Ok(PRODUCT.to_owned())
    }

    fn create_filtered_query_builder(
        &self,
        repository: &Arc<EntityRepository>,
        query: &str,
    ) -> Result<QueryBuilder, Thrown> {
        let mut query_builder = repository.create_query_builder("p", None)?;
        query_builder
            .and_where(vec![Value::from("p.isEnabled = :enabled")])?
            .set_parameter("enabled", true, None);

        self.entity_search_util.add_search_clause(
            &mut query_builder,
            query,
            &self.get_entity_class()?,
            Some(&["name".to_owned(), "description".to_owned()]),
        )?;

        Ok(query_builder)
    }

    fn get_label(&self, entity: &Value) -> Result<String, Thrown> {
        Ok(call(entity, "getName", &[])?
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()))
    }

    fn get_value(&self, entity: &Value) -> Result<Value, Thrown> {
        call(entity, "getId", &[])
    }

    fn get_attributes(&self, _entity: &Value) -> Result<PhpArray, Thrown> {
        if self.variant == Variant::Attributes {
            return Ok(php_array![
                "disabled" => true,
                "value" => "This value should be replaced with the result of getValue()",
                "text" => "This value should be replaced with the result of getText()",
            ]);
        }
        Ok(PhpArray::new())
    }

    fn is_granted(&self, security: &SecurityHelper) -> Result<bool, Thrown> {
        is_granted_unless_test_security(&self.request_stack, security)
    }

    fn get_group_by(&self) -> Result<Value, Thrown> {
        Ok(match self.variant {
            Variant::GroupBy | Variant::GroupByTranslated => Value::from("category.name"),
            Variant::Plain | Variant::Attributes => Value::Null,
        })
    }

    fn get_translation_domain(&self) -> Option<Result<Value, Thrown>> {
        (self.variant == Variant::GroupByTranslated).then(|| Ok(Value::from("autocomplete")))
    }
}

/// `class ExcludedValuesProductAutocompleter implements
/// EntityAutocompleterInterface`: reads the excluded values from the
/// request.
#[derive(Debug)]
struct ExcludedValuesProductAutocompleter {
    request_stack: RequestStack,
}

impl EntityAutocompleterInterface for ExcludedValuesProductAutocompleter {
    fn get_entity_class(&self) -> Result<String, Thrown> {
        Ok(PRODUCT.to_owned())
    }

    fn create_filtered_query_builder(
        &self,
        repository: &Arc<EntityRepository>,
        _query: &str,
    ) -> Result<QueryBuilder, Thrown> {
        let mut query_builder = repository.create_query_builder("o", None)?;

        let excluded = self.request_stack.get_current_request().map(|request| {
            request.with(|request| request.query().all().get(&Key::from("excluded")).cloned())
        });
        let excluded: Vec<Value> = match excluded.flatten() {
            Some(Value::Array(excluded)) => excluded
                .values()
                .filter(|value| matches!(value, Value::String(_)))
                .take(500)
                .cloned()
                .collect(),
            _ => Vec::new(),
        };

        if !excluded.is_empty() {
            query_builder
                .and_where(vec![Value::from("o.id NOT IN (:excluded)")])?
                .set_parameter("excluded", PhpArray::list(excluded), None);
        }

        Ok(query_builder)
    }

    fn get_label(&self, entity: &Value) -> Result<String, Thrown> {
        Ok(call(entity, "getName", &[])?
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()))
    }

    fn get_value(&self, entity: &Value) -> Result<Value, Thrown> {
        Ok(Value::from(
            call(entity, "getId", &[])?
                .to_php_string()
                .unwrap_or_default(),
        ))
    }

    fn get_attributes(&self, _entity: &Value) -> Result<PhpArray, Thrown> {
        Ok(PhpArray::new())
    }

    fn is_granted(&self, _security: &SecurityHelper) -> Result<bool, Thrown> {
        Ok(true)
    }

    fn get_group_by(&self) -> Result<Value, Thrown> {
        Ok(Value::Null)
    }
}

/// `InMemoryColorAutocompleter::MAX_RESULTS`.
const MAX_RESULTS: usize = 5;

/// `InMemoryColorAutocompleter::COLORS`.
const COLORS: [(&str, &str); 12] = [
    ("Red", "red"),
    ("Green", "green"),
    ("Blue", "blue"),
    ("Yellow", "yellow"),
    ("Purple", "purple"),
    ("Orange", "orange"),
    ("Pink", "pink"),
    ("Brown", "brown"),
    ("Black", "black"),
    ("White", "white"),
    ("Gray", "gray"),
    ("Cyan", "cyan"),
];

/// `final class InMemoryColorAutocompleter implements AutocompleterInterface`.
#[derive(Debug)]
struct InMemoryColorAutocompleter;

impl AutocompleterInterface for InMemoryColorAutocompleter {
    fn fetch_results(&self, query: &str, page: i64) -> Result<AutocompleteResults, Thrown> {
        let query = query.to_ascii_lowercase();
        let filtered: Vec<PhpArray> = COLORS
            .iter()
            .filter(|(text, _)| query.is_empty() || text.to_ascii_lowercase().contains(&query))
            .map(|(text, value)| php_array!["text" => *text, "value" => *value])
            .collect();

        let offset = usize::try_from((page - 1).max(0)).unwrap_or(0) * MAX_RESULTS;
        let page_results: Vec<PhpArray> = filtered
            .iter()
            .skip(offset)
            .take(MAX_RESULTS)
            .cloned()
            .collect();
        let has_next_page = filtered.len() > offset + MAX_RESULTS;

        Ok(AutocompleteResults::new(
            page_results,
            has_next_page,
            Vec::new(),
        ))
    }

    fn is_granted(&self, _security: &SecurityHelper) -> Result<bool, Thrown> {
        Ok(true)
    }
}

/// The argument at `position` or named `name` (with or without `$`).
pub fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .or_else(|| arguments.get(&Key::from(format!("${name}"))))
        .cloned()
        .unwrap_or(Value::Null)
}

/// A `TypeError` for a constructor argument.
pub fn type_error(class: &str, name: &str, value: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument (${name}) must be of another type, {} given",
            value.debug_type()
        ),
    )
}

/// The `RequestStack $requestStack` argument at `position`.
pub fn request_stack(class: &str, arguments: &PhpArray, position: i64) -> DiResult<RequestStack> {
    let value = argument(arguments, position, "requestStack");
    RequestStackObject::stack(&value).ok_or_else(|| type_error(class, "requestStack", &value))
}

/// `new CustomProductAutocompleter($requestStack, $entitySearchUtil)` (or
/// a subclass).
fn new_custom(class: &'static str, variant: Variant, arguments: &PhpArray) -> DiResult<Value> {
    let request_stack = request_stack(class, arguments, 0)?;
    let util = argument(arguments, 1, "entitySearchUtil");
    let entity_search_util =
        entity_search_util_of(&util).ok_or_else(|| type_error(class, "entitySearchUtil", &util))?;
    let autocompleter = CustomProductAutocompleter {
        variant,
        request_stack,
        entity_search_util,
    };
    Ok(AutocompleterObject::value(
        class,
        Autocompleter::Entity(Arc::new(autocompleter)),
    ))
}

/// The constructors of the fixture autocompleters.
pub fn register_classes(registry: &mut ClassRegistry) {
    type Constructor = fn(&PhpArray) -> DiResult<Value>;
    let constructors: [(&str, Constructor); 6] = [
        (CUSTOM_PRODUCT_AUTOCOMPLETER, |a| {
            new_custom(CUSTOM_PRODUCT_AUTOCOMPLETER, Variant::Plain, a)
        }),
        (CUSTOM_GROUP_BY_PRODUCT_AUTOCOMPLETER, |a| {
            new_custom(CUSTOM_GROUP_BY_PRODUCT_AUTOCOMPLETER, Variant::GroupBy, a)
        }),
        (CUSTOM_GROUP_BY_TRANSLATED_PRODUCT_AUTOCOMPLETER, |a| {
            new_custom(
                CUSTOM_GROUP_BY_TRANSLATED_PRODUCT_AUTOCOMPLETER,
                Variant::GroupByTranslated,
                a,
            )
        }),
        (CUSTOM_ATTRIBUTES_PRODUCT_AUTOCOMPLETER, |a| {
            new_custom(
                CUSTOM_ATTRIBUTES_PRODUCT_AUTOCOMPLETER,
                Variant::Attributes,
                a,
            )
        }),
        (EXCLUDED_VALUES_PRODUCT_AUTOCOMPLETER, |a| {
            let request_stack = request_stack(EXCLUDED_VALUES_PRODUCT_AUTOCOMPLETER, a, 0)?;
            Ok(AutocompleterObject::value(
                EXCLUDED_VALUES_PRODUCT_AUTOCOMPLETER,
                Autocompleter::Entity(Arc::new(ExcludedValuesProductAutocompleter {
                    request_stack,
                })),
            ))
        }),
        (IN_MEMORY_COLOR_AUTOCOMPLETER, |_| {
            Ok(AutocompleterObject::value(
                IN_MEMORY_COLOR_AUTOCOMPLETER,
                Autocompleter::Generic(Arc::new(InMemoryColorAutocompleter)),
            ))
        }),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
