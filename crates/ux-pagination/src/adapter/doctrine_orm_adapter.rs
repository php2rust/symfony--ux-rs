//! `DoctrineOrmAdapter`: offset, lookahead and cursor pagination of a
//! Doctrine ORM `QueryBuilder`.
//!
//! A source is the Doctrine bridge's `QueryBuilderObject`: what makes the
//! builder (the ORM's builder is bound to its thread). Each call makes a
//! new builder, as PHP works on `clone $source`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Adapter/DoctrineOrmAdapter.php

#![expect(
    clippy::disallowed_types,
    reason = "the entity manager is shared (Arc), as PHP shares objects"
)]

use core::result::Result as StdResult;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use php_value::datetime::{DateTime, DateTimeImmutable, date_default_timezone_get};
use php_value::object::{EnumCase, StdClass};
use php_value::ops::{to_int, to_string};
use php_value::{Key, PhpArray, Value, date_create};
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::Type;
use php2rust_doctrine_dbal::{Connection, WrapperParameterType};
use php2rust_doctrine_orm::QueryBuilder;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::mapping::class_metadata::ClassMetadata;
use php2rust_doctrine_orm::object::EntityObject;
use php2rust_doctrine_orm::query::context::HYDRATE_OBJECT;
use php2rust_doctrine_orm::query::expr::{From, Join, Order};
use php2rust_doctrine_orm::query::{Parameter, Parser, SortDirection};
use php2rust_doctrine_orm::query_builder::Sort;
use php2rust_doctrine_orm::tools::pagination::Paginator as DoctrinePaginator;
use symfony_doctrine_bridge::form::values::QueryBuilderObject;
use symfony_doctrine_bridge::types::abstract_uid_type::is_subclass;

use super::cursor_values::{extract_single_cursor_value, normalize_cursor_value, uid_string};
use super::doctrine_dbal_adapter::thrown;
use super::run_now::run_now;
use super::{
    CursorAdapterInterface, LookaheadAdapterInterface, OffsetAdapterInterface,
    PaginationAdapterInterface,
};
use crate::cursor::{CursorBoundary, CursorDirection, CursorOrder, CursorSlice};
use crate::php::json_encode;
use crate::{Error, Result};

/// `Symfony\UX\Pagination\Adapter\DoctrineOrmAdapter`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DoctrineOrmAdapter;

/// The Doctrine types a cursor field may have (`Types::INTEGER` ...).
const CURSOR_TYPES: [&str; 14] = [
    "integer",
    "bigint",
    "smallint",
    "string",
    "guid",
    "float",
    "decimal",
    "boolean",
    "date",
    "date_immutable",
    "datetime",
    "datetime_immutable",
    "datetimetz",
    "datetimetz_immutable",
];

/// `requireQueryBuilder`: a new builder of the source.
fn require_query_builder(source: &Value) -> Result<QueryBuilder> {
    let make = QueryBuilderObject::make_of(source)
        .ok_or_else(|| Error::invalid_argument("Source must be a Doctrine ORM QueryBuilder."))?;
    Ok(make()?)
}

/// `$queryBuilder->getEntityManager()`, as the entity manager.
fn entity_manager(query_builder: &QueryBuilder) -> Result<Arc<dyn EntityManagerInterface>> {
    Arc::clone(query_builder.get_entity_manager())
        .as_entity_manager()
        .ok_or_else(|| Error::runtime("The QueryBuilder has no EntityManager."))
}

/// `->getClassMetadata($class)`.
fn class_metadata(query_builder: &QueryBuilder, class: &str) -> Result<Arc<ClassMetadata>> {
    Ok(query_builder
        .get_entity_manager()
        .get_class_metadata(class)?)
}

/// `getRootEntities()[0]`.
fn first_root_entity(query_builder: &QueryBuilder) -> Result<String> {
    query_builder
        .get_root_entities()?
        .into_iter()
        .next()
        .ok_or_else(|| Error::runtime("QueryBuilder has no FROM clause."))
}

/// An array DQL part as a list of its values (`[]` for `null`).
fn dql_part(query_builder: &QueryBuilder, name: &str) -> Vec<Value> {
    match query_builder.get_dql_part(name) {
        Value::Array(parts) => parts.values().cloned().collect(),
        _ => Vec::new(),
    }
}

/// `getMainAlias($queryBuilder)`.
fn get_main_alias(query_builder: &QueryBuilder) -> Result<String> {
    let parts = dql_part(query_builder, "from");
    let alias = parts
        .first()
        .and_then(|part| match part {
            Value::Object(object) => object
                .downcast_ref::<From>()
                .map(|from| from.get_alias().to_owned()),
            _ => None,
        })
        .ok_or_else(|| Error::runtime("QueryBuilder has no FROM clause."))?;

    Ok(if alias.is_empty() {
        "entity".to_owned()
    } else {
        alias
    })
}

/// `assertCountableQuery($queryBuilder)`.
fn assert_countable_query(query_builder: &QueryBuilder) -> Result<()> {
    if query_builder.get_root_aliases()?.len() != 1 {
        return Err(Error::UnsupportedDoctrineQuery(
            "Cannot infer a correct count for a QueryBuilder with multiple root aliases. Use total() to provide the total explicitly.".to_owned(),
        ));
    }

    if !dql_part(query_builder, "groupBy").is_empty()
        || !matches!(query_builder.get_dql_part("having"), Value::Null)
    {
        return Err(Error::UnsupportedDoctrineQuery(
            "Cannot infer a correct count for a QueryBuilder using GROUP BY or HAVING. Use total(), lookahead(), or a custom pagination adapter.".to_owned(),
        ));
    }

    Ok(())
}

/// `/^([a-zA-Z_][a-zA-Z0-9_]*)\.([a-zA-Z_][a-zA-Z0-9_]*)$/D`: the alias and
/// the association of a join.
fn association_path(join: &str) -> Option<(&str, &str)> {
    fn is_identifier(part: &str) -> bool {
        let mut bytes = part.bytes();
        bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
    }
    join.split_once('.')
        .filter(|(alias, association)| is_identifier(alias) && is_identifier(association))
}

/// `hasCollectionValuedOrUnknownJoin($queryBuilder)`: whether a join can
/// give several SQL rows for one root entity.
fn has_collection_valued_or_unknown_join(query_builder: &QueryBuilder) -> Result<bool> {
    let mut pending = joins(query_builder);
    if pending.is_empty() {
        return Ok(false);
    }

    let root_entities = query_builder.get_root_entities()?;
    let mut aliases: HashMap<String, String> = HashMap::new();
    for (index, alias) in query_builder.get_root_aliases()?.into_iter().enumerate() {
        if let Some(entity) = root_entities.get(index) {
            aliases.insert(alias, entity.clone());
        }
    }

    while !pending.is_empty() {
        let mut remaining = Vec::new();
        let mut resolved = 0;

        for join in pending {
            let Some((source_alias, association)) = association_path(join.get_join()) else {
                return Ok(true);
            };
            let Some(entity) = aliases.get(source_alias) else {
                remaining.push(join);
                continue;
            };

            let metadata = class_metadata(query_builder, entity)?;
            let target_class = {
                let metadata = metadata.read();
                if !metadata.has_association(association)
                    || metadata.is_collection_valued_association(association)
                {
                    return Ok(true);
                }
                metadata.get_association_target_class(association)?
            };

            let Some(target_alias) = join.get_alias().filter(|alias| !alias.is_empty()) else {
                return Ok(true);
            };

            aliases.insert(target_alias.to_owned(), target_class);
            resolved += 1;
        }

        if resolved == 0 {
            return Ok(true);
        }

        pending = remaining;
    }

    Ok(false)
}

/// `getPaginatedResults($queryBuilder)`.
fn get_paginated_results(query_builder: &QueryBuilder) -> Result<Vec<Value>> {
    let query = query_builder.get_query()?;
    // Only joins that may duplicate root rows need Doctrine's collection
    // paginator. Association joins to one entity keep the LIMIT/OFFSET
    // semantics and can run as one plain query.
    if !has_collection_valued_or_unknown_join(query_builder)? {
        let rows = run_now(async { Ok(query.get_result(HYDRATE_OBJECT).await?) })?;
        return Ok(match rows {
            Value::Array(rows) => rows.values().cloned().collect(),
            _ => Vec::new(),
        });
    }

    let paginator = DoctrinePaginator::new(query, true);
    let results = run_now(async { Ok(paginator.get_iterator().await?) })?;

    Ok(results.values().cloned().collect())
}

/// `cursorParameterPrefix($queryBuilder, $count)`.
fn cursor_parameter_prefix(query_builder: &QueryBuilder, count: usize) -> String {
    let existing: HashSet<&str> = query_builder
        .get_parameters()
        .iter()
        .map(Parameter::get_name)
        .collect();
    let mut suffix = 0;
    loop {
        let prefix = if suffix == 0 {
            "ux_pagination_cursor".to_owned()
        } else {
            format!("ux_pagination_cursor_{suffix}")
        };
        if (0..count).all(|index| !existing.contains(format!("{prefix}_{index}").as_str())) {
            return prefix;
        }
        suffix += 1;
    }
}

/// `new \DateTime((string) $value)` (or `\DateTimeImmutable`) in the
/// default time zone, for a date cursor field.
fn cursor_date(field: &str, value: &Value, mutable: bool) -> Result<Value> {
    let invalid =
        || Error::invalid_argument(format!("Invalid date cursor value for field \"{field}\"."));
    let text = to_string(value).map_err(|_| invalid())?;
    let date = date_create::date_create(text.as_bytes(), None)
        .ok()
        .and_then(StdResult::ok)
        .ok_or_else(invalid)?
        .set_timezone(date_default_timezone_get());

    Ok(if mutable {
        DateTime::object(date)
    } else {
        date.object()
    })
}

/// `findUidType($connection, $name)`: the Doctrine type when it is one of
/// the bridge's UID types (`uuid`, `ulid`, a subclass).
fn find_uid_type(connection: &Connection, name: &str) -> Option<Arc<dyn Type>> {
    let types = connection.get_configuration().get_type_provider();
    if !types.has(name) {
        return None;
    }

    types
        .get(name)
        .ok()
        .filter(|r#type| is_subclass(r#type.class()))
}

/// `getDatabasePlatform()`.
fn database_platform(
    connection: &Connection,
) -> Result<&(dyn AbstractPlatform + Send + Sync + 'static)> {
    run_now(async {
        connection
            .get_database_platform()
            .await
            .map_err(|error| thrown(&error))
    })
}

/// `normalizeDoctrineCursorParameter($queryBuilder, $field, $value)`: the
/// value to bind and its Doctrine type.
fn normalize_doctrine_cursor_parameter(
    query_builder: &QueryBuilder,
    field: &str,
    value: &Value,
) -> Result<(Value, String)> {
    let resolved = resolve_field_path(query_builder, field)?;
    let r#type = resolved
        .metadata
        .read()
        .get_type_of_field(&resolved.field)
        .unwrap_or_default();

    // Symfony UID types (uuid, ulid): the cursor carries the string form, bound back as a UID
    // so the database compares it in its own storage format.
    let entity_manager = entity_manager(query_builder)?;
    let connection = entity_manager.get_connection();
    if let Some(uid_type) = find_uid_type(connection, &r#type) {
        let platform = database_platform(connection)?;
        let value = to_string(value)
            .ok()
            .and_then(|text| {
                uid_type
                    .convert_to_php_value(&Value::String(text), platform)
                    .ok()
            })
            .ok_or_else(|| {
                Error::invalid_argument(format!("Invalid UID cursor value for field \"{field}\"."))
            })?;

        return Ok((value, r#type));
    }

    if !CURSOR_TYPES.contains(&r#type.as_str()) {
        let doctrine_type = &r#type;
        return Err(Error::invalid_argument(format!(
            "Doctrine type \"{doctrine_type}\" of cursor field \"{field}\" is not supported.",
        )));
    }

    let value = match r#type.as_str() {
        // Cursor values are normalized to UTC, but Doctrine binds date and
        // datetime columns as wall time in PHP's default timezone.
        "date" | "datetime" | "datetimetz" => cursor_date(field, value, true)?,
        "date_immutable" | "datetime_immutable" | "datetimetz_immutable" => {
            cursor_date(field, value, false)?
        }
        _ => value.clone(),
    };

    Ok((value, r#type))
}

/// `['class' => $class, $key => $value]`.
fn class_entry(class: &str, key: &str, value: Value) -> Value {
    let mut entry = PhpArray::new();
    entry.insert(Key::from("class"), Value::from(class));
    entry.insert(Key::from(key), value);
    Value::Array(entry)
}

/// `normalizeCursorContextValue($queryBuilder, $value)`.
fn normalize_cursor_context_value(query_builder: &QueryBuilder, value: &Value) -> Result<Value> {
    match value {
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            Ok(value.clone())
        }
        Value::Array(array) => {
            let mut normalized = PhpArray::new();
            for (key, item) in array.iter() {
                normalized.insert(
                    key.clone(),
                    normalize_cursor_context_value(query_builder, item)?,
                );
            }
            if !normalized.is_list() {
                normalized.ksort();
            }
            Ok(Value::Array(normalized))
        }
        Value::Object(object) => {
            let class = object.class().to_owned();
            let date = object
                .downcast_ref::<DateTimeImmutable>()
                .cloned()
                .or_else(|| object.downcast_ref::<DateTime>().map(DateTime::get));
            if let Some(date) = date {
                return Ok(class_entry(
                    &class,
                    "value",
                    Value::from(date.format("Y-m-d H:i:s.uP").as_str()),
                ));
            }
            if let Some(case) = object.downcast_ref::<EnumCase>() {
                return Ok(case.value().map_or_else(
                    || class_entry(&class, "name", Value::from(case.name())),
                    |value| class_entry(&class, "value", value.clone()),
                ));
            }
            if let Some(uid) = uid_string(object) {
                return Ok(class_entry(&class, "value", Value::String(uid)));
            }
            if object.downcast_ref::<EntityObject>().is_some()
                && !entity_manager(query_builder)?.is_transient(&class)?
            {
                let identifier = class_metadata(query_builder, &class)?
                    .read()
                    .get_identifier_values(object)?;
                if identifier.is_empty() {
                    return Err(Error::runtime(format!(
                        "Cannot bind a cursor to the unsaved Doctrine object \"{class}\"."
                    )));
                }

                return Ok(class_entry(
                    &class,
                    "identifier",
                    normalize_cursor_context_value(query_builder, &Value::Array(identifier))?,
                ));
            }

            Err(Error::runtime(format!(
                "Cannot derive a stable cursor context from Doctrine parameter object \"{class}\". Use a scalar, enum, date, mapped entity, or change the query parameter."
            )))
        }
        Value::Resource(_) => Err(Error::runtime(format!(
            "Cannot derive a stable cursor context from Doctrine parameter of type \"{}\".",
            value.debug_type()
        ))),
    }
}

/// A parameter type as `getCursorContext()` writes it: an enum's name, a
/// type name, or a `Type` object (which has no public properties).
fn parameter_type(r#type: &WrapperParameterType) -> Value {
    match r#type {
        WrapperParameterType::Parameter(r#type) => Value::from(r#type.name()),
        WrapperParameterType::Array(r#type) => Value::from(r#type.name()),
        WrapperParameterType::Name(name) => Value::String(name.clone()),
        WrapperParameterType::Type(_) => StdClass::object(PhpArray::new()),
    }
}

/// `assertNoExistingCursorOrder($queryBuilder)`.
fn assert_no_existing_cursor_order(query_builder: &QueryBuilder) -> Result<()> {
    if dql_part(query_builder, "orderBy").is_empty() {
        return Ok(());
    }

    Err(Error::invalid_argument(
        "Doctrine cursor pagination owns ORDER BY. Remove the source QueryBuilder order and configure it with cursor()->orderBy().",
    ))
}

/// What `resolveFieldPath()` gives for a cursor field.
struct FieldPath {
    /// The associations to go through, from the root entity.
    associations: Vec<String>,
    /// The field of the last entity.
    field: String,
    /// The last entity's metadata.
    metadata: Arc<ClassMetadata>,
    /// Whether the value may be null.
    nullable: bool,
}

/// `resolveFieldPath($queryBuilder, $path)`: a mapped field of the root
/// entity, or one reached through single-valued associations
/// (`author.name`).
fn resolve_field_path(query_builder: &QueryBuilder, path: &str) -> Result<FieldPath> {
    let entity = first_root_entity(query_builder)?;
    let mut metadata = class_metadata(query_builder, &entity)?;
    let mut associations: Vec<String> = path.split('.').map(str::to_owned).collect();
    let field = associations.pop().unwrap_or_default();
    let mut nullable = false;

    for association in &associations {
        let target_class = {
            let metadata = metadata.read();
            if !metadata.has_association(association)
                || !metadata.is_single_valued_association(association)
            {
                return Err(Error::invalid_argument(format!(
                    "Invalid cursor field \"{path}\" for entity \"{entity}\". \"{association}\" is not a single-valued association of \"{}\".",
                    metadata.get_name()
                )));
            }

            // An inverse side (without join columns) or a nullable join column may leave the association empty
            let join_columns = &metadata.get_association_mapping(association)?.join_columns;
            nullable = nullable
                || join_columns.is_empty()
                || join_columns
                    .iter()
                    .any(|join_column| join_column.nullable != Some(false));

            metadata.get_association_target_class(association)?
        };
        metadata = class_metadata(query_builder, &target_class)?;
    }

    {
        let metadata = metadata.read();
        if !metadata.get_field_names().contains(&field) {
            return Err(Error::invalid_argument(format!(
                "Invalid cursor field \"{path}\" for entity \"{entity}\". Cursor fields must be mapped scalar fields, not associations."
            )));
        }
        nullable = nullable || metadata.get_field_mapping(&field)?.nullable == Some(true);
    }

    Ok(FieldPath {
        associations,
        field,
        metadata,
        nullable,
    })
}

/// The joins of the query, in order.
fn joins(query_builder: &QueryBuilder) -> Vec<Join> {
    dql_part(query_builder, "join")
        .iter()
        .filter_map(Value::as_array)
        .flat_map(PhpArray::values)
        .filter_map(|join| match join {
            Value::Object(object) => object.downcast_ref::<Join>().cloned(),
            _ => None,
        })
        .collect()
}

/// `cursorFieldExpression($queryBuilder, $rootAlias, $path)`: the DQL path
/// of a cursor field, joining its associations unless the query already
/// does.
fn cursor_field_expression(
    query_builder: &mut QueryBuilder,
    root_alias: &str,
    path: &str,
) -> Result<String> {
    let resolved = resolve_field_path(query_builder, path)?;
    let mut alias = root_alias.to_owned();

    for association in &resolved.associations {
        let join = format!("{alias}.{association}");
        alias = match find_join_alias(query_builder, &join) {
            Some(alias) => alias,
            None => add_cursor_join(query_builder, &join)?,
        };
    }

    Ok(format!("{alias}.{}", resolved.field))
}

/// `findJoinAlias($queryBuilder, $join)`: only joins without a condition
/// are reused, since a condition can hide the association that the cursor
/// reads from each entity.
fn find_join_alias(query_builder: &QueryBuilder, join: &str) -> Option<String> {
    joins(query_builder)
        .iter()
        .filter(|existing| existing.get_join() == join && existing.get_condition().is_null())
        .find_map(|existing| {
            existing
                .get_alias()
                .filter(|alias| !alias.is_empty())
                .map(str::to_owned)
        })
}

/// `addCursorJoin($queryBuilder, $join)`: a `LEFT JOIN` keeps the rows
/// whose association is empty; to-one joins never duplicate rows.
fn add_cursor_join(query_builder: &mut QueryBuilder, join: &str) -> Result<String> {
    let aliases = query_builder.get_all_aliases()?;
    let mut index = 0;
    let alias = loop {
        let alias = format!("ux_pagination_join_{index}");
        if !aliases.contains(&alias) {
            break alias;
        }
        index += 1;
    };

    query_builder.left_join(join, &alias, None, None, None)?;

    Ok(alias)
}

/// `nullsSortLargest($platform)`: `NULL` sorts after every value on
/// PostgreSQL, Oracle and DB2, before every value elsewhere.
fn nulls_sort_largest(platform: &dyn AbstractPlatform) -> bool {
    platform
        .class()
        .strip_prefix("Doctrine\\DBAL\\Platforms\\")
        .is_some_and(|name| {
            matches!(
                name,
                "PostgreSQLPlatform" | "PostgreSQL120Platform" | "OraclePlatform" | "DB2Platform"
            )
        })
}

/// `cursorComparison(...)`: the condition keeping the rows strictly beyond
/// the boundary value on one field, or `None` when no row can lie beyond
/// it.
///
/// A comparison with `NULL` is never true, so the `NULL` side of the
/// boundary is spelled out with `IS NULL` and `IS NOT NULL`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the parameters of the upstream method"
)]
fn cursor_comparison(
    field: &str,
    operator: char,
    parameter: &str,
    is_null: bool,
    nullable: bool,
    nulls_sort_largest: bool,
) -> Option<String> {
    // Whether the rows beyond the boundary are on the side where NULLs sort
    let toward_nulls = nulls_sort_largest == (operator == '>');

    match (is_null, nullable && toward_nulls) {
        (true, _) => (!toward_nulls).then(|| format!("{field} IS NOT NULL")),
        (false, true) => Some(format!(
            "({field} {operator} :{parameter} OR {field} IS NULL)"
        )),
        (false, false) => Some(format!("{field} {operator} :{parameter}")),
    }
}

/// `readAssociationPath($queryBuilder, $item, $path)`: the value at the
/// end of the path, or null when an association on it is empty.
fn read_association_path(query_builder: &QueryBuilder, item: &Value, path: &str) -> Result<Value> {
    let entity_manager = entity_manager(query_builder)?;
    let mut metadata = class_metadata(query_builder, &first_root_entity(query_builder)?)?;
    let mut value = item.clone();

    for (depth, step) in path.split('.').enumerate() {
        let object = match &value {
            Value::Object(object) => object,
            Value::Null if depth > 0 => return Ok(Value::Null),
            _ => {
                return Err(Error::runtime(format!(
                    "Cannot extract cursor field \"{path}\" from item of type \"{}\".",
                    item.debug_type()
                )));
            }
        };

        let (next, target_class) = {
            let metadata = metadata.read();
            let target_class = metadata
                .has_association(step)
                .then(|| metadata.get_association_target_class(step))
                .transpose()?;
            (metadata.get_field_value(object, step)?, target_class)
        };
        if let Some(target_class) = target_class {
            metadata = class_metadata(query_builder, &target_class)?;
            // A related entity the query did not select is an uninitialized proxy
            if let Value::Object(object) = &next {
                run_now(async { Ok(entity_manager.initialize_object(object).await?) })?;
            }
        }
        value = next;
    }

    Ok(value)
}

/// `extractOrmCursorValues(...)`: the cursor values of an item.
fn extract_orm_cursor_values(
    query_builder: &QueryBuilder,
    item: &Value,
    fields: &[String],
) -> Result<Vec<Value>> {
    fields
        .iter()
        .map(|field| {
            let nullable = resolve_field_path(query_builder, field)?.nullable;
            if field.contains('.') {
                let value = read_association_path(query_builder, item, field)?;
                normalize_cursor_value(&value, nullable)
            } else {
                extract_single_cursor_value(item, field, nullable)
            }
        })
        .collect()
}

/// `unbindUnusedParameters($queryBuilder)`: drops the parameters that the
/// query no longer names (those of the `SELECT` and the `ORDER BY` that a
/// count removes).
fn unbind_unused_parameters(query_builder: &mut QueryBuilder) -> Result<()> {
    if query_builder.get_parameters().is_empty() {
        return Ok(());
    }

    let query = query_builder.get_query()?;
    let result = Parser::new(&query)?.parse()?;
    let parameters = query_builder
        .get_parameters()
        .iter()
        .filter(|parameter| {
            result
                .borrow()
                .get_parameter_mappings()
                .contains_key(&Key::from(parameter.get_name()))
        })
        .cloned()
        .collect();
    query_builder.set_parameters(parameters);

    Ok(())
}

/// `ensureDeterministicCursorFields($queryBuilder, $cursorFields)`: the
/// identifier fields are added as tie-breakers.
fn ensure_deterministic_cursor_fields(
    query_builder: &QueryBuilder,
    mut cursor_fields: Vec<String>,
) -> Result<Vec<String>> {
    let entity = first_root_entity(query_builder)?;
    let identifiers = class_metadata(query_builder, &entity)?
        .read()
        .get_identifier_field_names()
        .to_vec();
    if identifiers.is_empty() {
        return Err(Error::runtime(format!(
            "Entity \"{entity}\" has no identifier field."
        )));
    }

    let lowercase_cursor_fields: Vec<String> = cursor_fields
        .iter()
        .map(|field| field.to_ascii_lowercase())
        .collect();
    for identifier in identifiers {
        if !lowercase_cursor_fields.contains(&identifier.to_ascii_lowercase()) {
            cursor_fields.push(identifier);
        }
    }

    Ok(cursor_fields)
}

/// The `WHERE` part of a boundary: rows after it (or before it, going
/// backward), by the cursor fields in turn, with their values bound.
/// `fields` are the DQL paths of `cursor_fields`.
fn restrict_to_boundary(
    query_builder: &mut QueryBuilder,
    fields: &[String],
    cursor_fields: &[String],
    direction: CursorDirection,
    boundary: &CursorBoundary,
) -> Result<()> {
    let values = &boundary.values;
    if values.len() != cursor_fields.len() {
        return Err(Error::invalid_argument(
            "Cursor values count does not match cursor fields count.",
        ));
    }

    // Forward keeps items after the cursor, backward keeps items before it.
    let after = if direction == CursorDirection::Asc {
        '>'
    } else {
        '<'
    };
    let operator = if boundary.points_forward() {
        after
    } else if after == '>' {
        '<'
    } else {
        '>'
    };
    let prefix = cursor_parameter_prefix(query_builder, fields.len());
    let nulls_sort_largest = nulls_sort_largest(database_platform(
        entity_manager(query_builder)?.get_connection(),
    )?);

    // Build tuple comparison: (A > x) OR (A = x AND B > y) OR (A = x AND B = y AND C > z)
    let mut conditions = Vec::with_capacity(fields.len());
    for (i, field) in fields.iter().enumerate() {
        let nullable = resolve_field_path(query_builder, &cursor_fields[i])?.nullable;
        let Some(comparison) = cursor_comparison(
            field,
            operator,
            &format!("{prefix}_{i}"),
            values[i].is_null(),
            nullable,
            nulls_sort_largest,
        ) else {
            // No value lies beyond a NULL that sorts last
            continue;
        };
        let mut condition: Vec<String> = fields[..i]
            .iter()
            .enumerate()
            .map(|(j, previous)| {
                if values[j].is_null() {
                    format!("{previous} IS NULL")
                } else {
                    format!("{previous} = :{prefix}_{j}")
                }
            })
            .collect();
        condition.push(comparison);
        conditions.push(format!("({})", condition.join(" AND ")));
    }

    let condition = if conditions.is_empty() {
        "1 = 0".to_owned()
    } else {
        conditions.join(" OR ")
    };
    query_builder.and_where(vec![Value::from(condition.as_str())])?;

    for (index, value) in values.iter().enumerate() {
        if value.is_null() {
            continue;
        }
        let (value, r#type) =
            normalize_doctrine_cursor_parameter(query_builder, &cursor_fields[index], value)?;
        query_builder.set_parameter(
            format!("{prefix}_{index}").as_str(),
            value,
            Some(WrapperParameterType::from(r#type.as_str())),
        );
    }

    Ok(())
}

/// The slice of the fetched items: the extra item dropped, the display
/// order restored, and the boundaries of the pages around it.
fn cursor_slice(
    query_builder: &QueryBuilder,
    mut items: Vec<Value>,
    limit: i64,
    cursor_fields: &[String],
    boundary: Option<&CursorBoundary>,
) -> Result<CursorSlice> {
    let forward = boundary.is_none_or(CursorBoundary::points_forward);
    let has_extra = items.len() > usize::try_from(limit).unwrap_or(0);
    if has_extra {
        items.pop();
    }

    if !forward {
        items.reverse();
    }

    let first_cursor = items
        .first()
        .map(|item| extract_orm_cursor_values(query_builder, item, cursor_fields))
        .transpose()?;
    let last_cursor = items
        .last()
        .map(|item| extract_orm_cursor_values(query_builder, item, cursor_fields))
        .transpose()?;

    let (next, previous, has_next) = if forward {
        // Coming forward: a previous page exists whenever a cursor was used
        let has_next = has_extra;
        let previous = boundary.and(first_cursor).map(CursorBoundary::backward);
        let next = last_cursor.filter(|_| has_next).map(CursorBoundary::new);
        (next, previous, has_next)
    } else {
        // Coming backward: the page we came from is the next page
        let has_next = !items.is_empty();
        let next = last_cursor.map(CursorBoundary::new);
        let previous = first_cursor
            .filter(|_| has_extra)
            .map(CursorBoundary::backward);
        (next, previous, has_next)
    };

    Ok(CursorSlice::new(items, next, previous, has_next))
}

impl DoctrineOrmAdapter {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Adapter\\DoctrineOrmAdapter";

    /// `resolveCursorFields($source, $cursorField)`: a string or a list,
    /// with the identifier fields added as tie-breakers.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for another source, an empty list, a
    /// field that is not a non-empty string or not a mapped scalar field;
    /// `RuntimeException` for a builder without a `FROM`
    /// clause or an entity without an identifier.
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn resolve_cursor_fields(
        self,
        source: &Value,
        cursor_field: &Value,
    ) -> Result<Vec<String>> {
        let query_builder = require_query_builder(source)?;
        get_main_alias(&query_builder)?;

        let fields: Vec<Value> = match cursor_field {
            Value::Array(array) => array.values().cloned().collect(),
            other => vec![other.clone()],
        };
        let mut names = Vec::with_capacity(fields.len());
        for field in &fields {
            match field {
                Value::String(field) if !field.as_bytes().is_empty() => {
                    names.push(field.to_string_lossy().into_owned());
                }
                _ => {
                    return Err(Error::invalid_argument(
                        "Cursor fields must be non-empty strings.",
                    ));
                }
            }
        }
        if names.is_empty() {
            return Err(Error::invalid_argument(
                "Cursor fields must be non-empty strings.",
            ));
        }

        for name in &names {
            resolve_field_path(&query_builder, name)?;
        }

        ensure_deterministic_cursor_fields(&query_builder, names)
    }
}

impl PaginationAdapterInterface for DoctrineOrmAdapter {
    fn supports(&self, source: &Value) -> bool {
        QueryBuilderObject::make_of(source).is_some()
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_offset(&self) -> Option<&dyn OffsetAdapterInterface> {
        Some(self)
    }

    fn as_lookahead(&self) -> Option<&dyn LookaheadAdapterInterface> {
        Some(self)
    }

    fn as_cursor(&self) -> Option<&dyn CursorAdapterInterface> {
        Some(self)
    }
}

impl OffsetAdapterInterface for DoctrineOrmAdapter {
    fn slice(&self, source: &Value, offset: i64, limit: i64) -> Result<Vec<Value>> {
        let mut query_builder = require_query_builder(source)?;
        query_builder
            .set_first_result(Some(offset))
            .set_max_results(Some(limit))?;

        get_paginated_results(&query_builder)
    }

    fn count(&self, source: &Value) -> Result<i64> {
        let mut query_builder = require_query_builder(source)?;
        assert_countable_query(&query_builder)?;

        let alias = get_main_alias(&query_builder)?;

        // Reset pagination limits and ordering (ORDER BY is unnecessary for COUNT)
        query_builder
            .set_max_results(None)?
            .set_first_result(None)
            .reset_dql_part("orderBy");

        // Collection-valued and arbitrary joins can duplicate root rows.
        // To-one association joins preserve one row per root entity.
        let count_expression = if has_collection_valued_or_unknown_join(&query_builder)? {
            format!("COUNT(DISTINCT {alias})")
        } else {
            format!("COUNT({alias})")
        };

        query_builder.select(vec![Value::from(count_expression.as_str())])?;

        unbind_unused_parameters(&mut query_builder)?;

        let query = query_builder.get_query()?;
        let count = run_now(async { Ok(query.get_single_scalar_result().await?) })?;

        Ok(to_int(&count))
    }
}

impl LookaheadAdapterInterface for DoctrineOrmAdapter {
    fn slice_with_lookahead(
        &self,
        source: &Value,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Value>, bool)> {
        let mut query_builder = require_query_builder(source)?;
        query_builder
            .set_first_result(Some(offset))
            .set_max_results(Some(limit + 1))?;

        let mut items = get_paginated_results(&query_builder)?;

        let has_more = items.len() > usize::try_from(limit).unwrap_or(0);
        if has_more {
            items.pop();
        }

        Ok((items, has_more))
    }
}

impl CursorAdapterInterface for DoctrineOrmAdapter {
    fn resolve_cursor_order(
        &self,
        source: &Value,
        fields: Option<&[String]>,
        direction: Option<&str>,
    ) -> Result<CursorOrder> {
        let (Some(fields), Some(direction)) = (fields, direction) else {
            return Err(Error::invalid_argument(
                "Doctrine ORM cursor pagination requires an explicit orderBy().",
            ));
        };
        let fields = Value::Array(PhpArray::list(
            fields.iter().map(|f| Value::from(f.as_str())),
        ));

        CursorOrder::by_fields(&self.resolve_cursor_fields(source, &fields)?, direction)
    }

    fn get_cursor_context(&self, source: &Value, context: Option<&str>) -> Result<String> {
        let query_builder = require_query_builder(source)?;

        let entities = query_builder.get_root_entities()?;
        let [entity] = entities.as_slice() else {
            return Err(Error::runtime(
                "Cursor pagination requires exactly one Doctrine root entity.",
            ));
        };

        let mut parameters = PhpArray::new();
        for parameter in query_builder.get_parameters() {
            let mut entry = PhpArray::new();
            entry.insert(Key::from("type"), parameter_type(parameter.get_type()));
            entry.insert(
                Key::from("value"),
                normalize_cursor_context_value(&query_builder, parameter.get_value())?,
            );
            parameters.insert(Key::from(parameter.get_name()), Value::Array(entry));
        }
        parameters.ksort();

        let mut fingerprint = PhpArray::new();
        fingerprint.insert(Key::from("adapter"), Value::from(Self::CLASS));
        fingerprint.insert(Key::from("entity"), Value::from(entity.as_str()));
        fingerprint.insert(
            Key::from("dql"),
            Value::from(query_builder.get_dql()?.as_str()),
        );
        fingerprint.insert(Key::from("parameters"), Value::Array(parameters));
        fingerprint.insert(
            Key::from("context"),
            context.map_or(Value::Null, Value::from),
        );

        json_encode(&Value::Array(fingerprint))
    }

    fn slice_with_cursor(
        &self,
        source: &Value,
        boundary: Option<&CursorBoundary>,
        limit: i64,
        order: &CursorOrder,
    ) -> Result<CursorSlice> {
        let mut query_builder = require_query_builder(source)?;

        let (Some(cursor_fields), Some(direction)) = (order.get_fields(), order.get_direction())
        else {
            return Err(Error::invalid_argument(
                "Doctrine ORM cursor pagination requires a field-based cursor order.",
            ));
        };

        let alias = get_main_alias(&query_builder)?;
        assert_no_existing_cursor_order(&query_builder)?;
        let fields = cursor_fields
            .iter()
            .map(|field| cursor_field_expression(&mut query_builder, &alias, field))
            .collect::<Result<Vec<_>>>()?;
        let forward = boundary.is_none_or(CursorBoundary::points_forward);

        if let Some(boundary) = boundary {
            restrict_to_boundary(
                &mut query_builder,
                &fields,
                cursor_fields,
                direction,
                boundary,
            )?;
        }

        // Backward navigation queries in reverse order, then restores display order
        let query_direction = match (forward, direction) {
            (true, CursorDirection::Asc) | (false, CursorDirection::Desc) => {
                SortDirection::Ascending
            }
            (true, CursorDirection::Desc) | (false, CursorDirection::Asc) => {
                SortDirection::Descending
            }
        };
        query_builder.reset_dql_part("orderBy");
        for field in &fields {
            query_builder.add_order_by(
                Sort::from(field.as_str()),
                Some(Order::Direction(query_direction)),
            )?;
        }

        // Fetch limit + 1 to detect an adjacent page
        query_builder.set_max_results(Some(limit + 1))?;
        let items = get_paginated_results(&query_builder)?;

        cursor_slice(&query_builder, items, limit, cursor_fields, boundary)
    }
}
