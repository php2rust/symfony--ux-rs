//! `DoctrineDbalAdapter`: offset, lookahead and cursor pagination of a
//! Doctrine DBAL `QueryBuilder`.
//!
//! A source is a [`DbalQueryBuilderObject`]: the connection and what
//! configures the builder. Each call builds a new builder from it, as PHP
//! works on `clone $source`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Adapter/DoctrineDbalAdapter.php

use std::collections::HashSet;

use php_value::datetime::{DateTime, DateTimeImmutable};
use php_value::object::{EnumCase, StdClass};
use php_value::ops::to_int;
use php_value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::query::QueryBuilder;
use php2rust_doctrine_dbal::{Connection, Exception, ParameterType, WrapperParameterType};

use super::cursor_values::{assert_unique_tuples, extract_cursor_values};
use super::dbal_query_builder_object::DbalQueryBuilderObject;
use super::run_now::run_now;
use super::{
    CursorAdapterInterface, LookaheadAdapterInterface, OffsetAdapterInterface,
    PaginationAdapterInterface,
};
use crate::cursor::cursor_order::CursorDirection;
use crate::cursor::{CursorBoundary, CursorOrder, CursorSlice};
use crate::php::json_encode;
use crate::{Error, Result};

/// `Symfony\UX\Pagination\Adapter\DoctrineDbalAdapter`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DoctrineDbalAdapter;

/// A builder of the source's connection.
type Builder<'c> = QueryBuilder<'c, Connection>;

/// What a DBAL call threw, passed on.
pub(super) fn thrown(e: &Exception) -> Error {
    Error::Thrown {
        class: e.class().to_owned(),
        message: e.message().to_string_lossy().into_owned(),
    }
}

impl DoctrineDbalAdapter {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Adapter\\DoctrineDbalAdapter";

    /// `resolveCursorFields($source, $cursorField)`: a string or a list.
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for another source, an empty list, a
    /// field that is not a string or not a (qualified) column name.
    pub fn resolve_cursor_fields(
        self,
        source: &Value,
        cursor_field: &Value,
    ) -> Result<Vec<String>> {
        require_query_builder(source)?;

        let fields: Vec<Value> = match cursor_field {
            Value::Array(array) => array.values().cloned().collect(),
            other => vec![other.clone()],
        };
        if fields.is_empty() {
            return Err(Error::invalid_argument(
                "At least one cursor field is required.",
            ));
        }
        let mut names = Vec::with_capacity(fields.len());
        for field in &fields {
            let Value::String(field) = field else {
                return Err(Error::invalid_argument(
                    "DBAL cursor fields must be non-empty strings.",
                ));
            };
            let field = field.to_string_lossy().into_owned();
            if !is_column_name(&field) {
                return Err(Error::invalid_argument(format!(
                    "Invalid DBAL cursor field \"{field}\". Use a column name or a qualified column name."
                )));
            }
            names.push(field);
        }

        Ok(names)
    }
}

/// `/^(?:[a-zA-Z_][a-zA-Z0-9_]*\.)?[a-zA-Z_][a-zA-Z0-9_]*$/D`.
fn is_column_name(field: &str) -> bool {
    fn is_identifier(part: &str) -> bool {
        let mut bytes = part.bytes();
        bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
    }
    match field.split_once('.') {
        Some((qualifier, column)) => is_identifier(qualifier) && is_identifier(column),
        None => is_identifier(field),
    }
}

/// `requireQueryBuilder($source)`.
fn require_query_builder(source: &Value) -> Result<&DbalQueryBuilderObject> {
    DbalQueryBuilderObject::of(source)
        .ok_or_else(|| Error::invalid_argument("Source must be a Doctrine DBAL QueryBuilder."))
}

/// `->executeQuery()->fetchAllAssociative()`.
fn fetch_all_associative(builder: &Builder<'_>) -> Result<Vec<Value>> {
    let mut result = run_now(async { builder.execute_query().await.map_err(|e| thrown(&e)) })?;
    Ok(result
        .fetch_all_associative()
        .map_err(|e| thrown(&e))?
        .into_iter()
        .map(Value::Array)
        .collect())
}

/// `getSQL()`.
fn get_sql(builder: &Builder<'_>) -> Result<String> {
    builder.get_sql().map_err(|e| thrown(&e))
}

/// `hasOrderBy($queryBuilder)`.
fn has_order_by(builder: &Builder<'_>) -> Result<bool> {
    let mut without_order = builder.clone();
    without_order.reset_order_by();

    Ok(get_sql(builder)? != get_sql(&without_order)?)
}

/// `cursorParameterName($prefix, $index)`.
fn cursor_parameter_name(prefix: &str, index: usize) -> String {
    format!("{prefix}_{index}")
}

/// `cursorParameterPrefix($queryBuilder, $count)`.
fn cursor_parameter_prefix(builder: &Builder<'_>, count: usize) -> String {
    let existing: HashSet<String> = builder
        .get_parameters()
        .keys()
        .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
        .collect();
    let mut suffix = 0;
    loop {
        let prefix = if suffix == 0 {
            "ux_pagination_cursor".to_owned()
        } else {
            format!("ux_pagination_cursor_{suffix}")
        };
        if (0..count).all(|index| !existing.contains(&cursor_parameter_name(&prefix, index))) {
            return prefix;
        }
        suffix += 1;
    }
}

/// `normalizeCursorContextValue($value)`.
fn normalize_cursor_context_value(value: &Value) -> Result<Value> {
    match value {
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            Ok(value.clone())
        }
        Value::Array(array) => {
            let mut normalized = PhpArray::new();
            for (key, item) in array.iter() {
                normalized.insert(key.clone(), normalize_cursor_context_value(item)?);
            }
            if !normalized.is_list() {
                normalized.ksort();
            }
            Ok(Value::Array(normalized))
        }
        Value::Object(object) => {
            let date = object
                .downcast_ref::<DateTimeImmutable>()
                .cloned()
                .or_else(|| object.downcast_ref::<DateTime>().map(DateTime::get));
            if let Some(date) = date {
                return Ok(class_entry(
                    object.class(),
                    "value",
                    Value::from(date.format("Y-m-d H:i:s.uP").as_str()),
                ));
            }
            if let Some(case) = object.downcast_ref::<EnumCase>() {
                return Ok(case.value().map_or_else(
                    || class_entry(object.class(), "name", Value::from(case.name())),
                    |value| class_entry(object.class(), "value", value.clone()),
                ));
            }
            Err(unstable(value))
        }
        Value::Resource(_) => Err(unstable(value)),
    }
}

/// `['class' => $class, $key => $value]`.
fn class_entry(class: &str, key: &str, value: Value) -> Value {
    let mut entry = PhpArray::new();
    entry.insert(Key::from("class"), Value::from(class));
    entry.insert(Key::from(key), value);
    Value::Array(entry)
}

/// The error for a parameter value that has no stable form.
fn unstable(value: &Value) -> Error {
    Error::runtime(format!(
        "Cannot derive a stable cursor context from Doctrine DBAL parameter of type \"{}\". Use a scalar, enum, date, or array value.",
        value.debug_type()
    ))
}

/// A parameter type as `getCursorContext()` writes it: an enum's name, a
/// type name, or a `Type` object (which has no public properties).
fn parameter_type(r#type: Option<&WrapperParameterType>) -> Value {
    match r#type {
        None => Value::Null,
        Some(WrapperParameterType::Parameter(r#type)) => Value::from(r#type.name()),
        Some(WrapperParameterType::Array(r#type)) => Value::from(r#type.name()),
        Some(WrapperParameterType::Name(name)) => Value::String(name.clone()),
        Some(WrapperParameterType::Type(_)) => StdClass::object(PhpArray::new()),
    }
}

/// The `WHERE` part of a boundary: rows after it (or before it, going
/// backward), by the cursor fields in turn.
fn restrict_to_boundary(
    builder: &mut Builder<'_>,
    fields: &[String],
    direction: &str,
    boundary: &CursorBoundary,
) -> Result<()> {
    let forward = boundary.points_forward();
    if boundary.values.len() != fields.len() {
        return Err(Error::invalid_argument(
            "Cursor values count does not match cursor fields count.",
        ));
    }

    let after = if direction == "ASC" { '>' } else { '<' };
    let operator = if forward {
        after
    } else if after == '>' {
        '<'
    } else {
        '>'
    };
    let mut conditions = Vec::with_capacity(fields.len());
    let mut parameters = Vec::with_capacity(fields.len());
    let prefix = cursor_parameter_prefix(builder, fields.len());

    for (index, field) in fields.iter().enumerate() {
        let mut parts: Vec<String> = fields[..index]
            .iter()
            .enumerate()
            .map(|(previous, previous_field)| {
                format!(
                    "{previous_field} = :{}",
                    cursor_parameter_name(&prefix, previous)
                )
            })
            .collect();
        parts.push(format!(
            "{field} {operator} :{}",
            cursor_parameter_name(&prefix, index)
        ));
        conditions.push(format!("({})", parts.join(" AND ")));
        parameters.push((
            cursor_parameter_name(&prefix, index),
            boundary.values[index].clone(),
        ));
    }

    builder.and_where(conditions.join(" OR ").as_str(), []);
    for (name, value) in parameters {
        builder.set_parameter(name.as_str(), value, ParameterType::String);
    }

    Ok(())
}

impl PaginationAdapterInterface for DoctrineDbalAdapter {
    fn supports(&self, source: &Value) -> bool {
        DbalQueryBuilderObject::of(source).is_some()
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

impl OffsetAdapterInterface for DoctrineDbalAdapter {
    fn slice(&self, source: &Value, offset: i64, limit: i64) -> Result<Vec<Value>> {
        let source = require_query_builder(source)?;
        let mut builder = source.build();
        builder
            .set_first_result(offset)
            .set_max_results(Some(limit));

        fetch_all_associative(&builder)
    }

    fn count(&self, source: &Value) -> Result<i64> {
        let source = require_query_builder(source)?;
        let mut builder = source.build();
        builder.set_first_result(0).set_max_results(None);
        builder.reset_order_by();

        let mut count_query = builder.sub();
        count_query
            .select(&["COUNT(*)"])
            .from(
                &format!("({})", get_sql(&builder)?),
                Some("_ux_pagination_count"),
            )
            .set_parameters(
                builder.get_parameters().clone(),
                builder.get_parameter_types().iter().cloned(),
            );

        let mut result =
            run_now(async { count_query.execute_query().await.map_err(|e| thrown(&e)) })?;
        let count = result.fetch_one().map_err(|e| thrown(&e))?;
        match count {
            Some(Value::Int(count)) => Ok(count),
            Some(Value::String(count))
                if !count.as_bytes().is_empty()
                    && count.as_bytes().iter().all(u8::is_ascii_digit) =>
            {
                Ok(to_int(&Value::String(count)))
            }
            other => Err(Error::runtime(format!(
                "Doctrine DBAL count query must return a non-negative integer, got \"{}\".",
                other.unwrap_or(Value::Bool(false)).debug_type()
            ))),
        }
    }
}

impl LookaheadAdapterInterface for DoctrineDbalAdapter {
    fn slice_with_lookahead(
        &self,
        source: &Value,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Value>, bool)> {
        let source = require_query_builder(source)?;
        let mut builder = source.build();
        builder
            .set_first_result(offset)
            .set_max_results(Some(limit + 1));
        let mut items = fetch_all_associative(&builder)?;

        let has_more = items.len() > usize::try_from(limit).unwrap_or(0);
        if has_more {
            items.pop();
        }

        Ok((items, has_more))
    }
}

impl CursorAdapterInterface for DoctrineDbalAdapter {
    fn resolve_cursor_order(
        &self,
        source: &Value,
        fields: Option<&[String]>,
        direction: Option<&str>,
    ) -> Result<CursorOrder> {
        let (Some(fields), Some(direction)) = (fields, direction) else {
            return Err(Error::invalid_argument(
                "Doctrine DBAL cursor pagination requires an explicit orderBy().",
            ));
        };
        let fields = Value::Array(PhpArray::list(
            fields.iter().map(|f| Value::from(f.as_str())),
        ));

        CursorOrder::by_fields(&self.resolve_cursor_fields(source, &fields)?, direction)
    }

    fn get_cursor_context(&self, source: &Value, context: Option<&str>) -> Result<String> {
        let source = require_query_builder(source)?;
        let builder = source.build();
        let types = builder.get_parameter_types();
        let mut parameters = PhpArray::new();
        for (name, value) in builder.get_parameters().iter() {
            let r#type = types.iter().find(|(key, _)| key == name).map(|(_, t)| t);
            let mut parameter = PhpArray::new();
            parameter.insert(Key::from("type"), parameter_type(r#type));
            parameter.insert(Key::from("value"), normalize_cursor_context_value(value)?);
            parameters.insert(name.clone(), Value::Array(parameter));
        }
        parameters.ksort();

        let mut fingerprint = PhpArray::new();
        fingerprint.insert(Key::from("adapter"), Value::from(Self::CLASS));
        fingerprint.insert(Key::from("sql"), Value::from(get_sql(&builder)?.as_str()));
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
        let source = require_query_builder(source)?;
        let mut builder = source.build();
        let (Some(fields), Some(direction)) = (
            order.get_fields(),
            order.get_direction().map(CursorDirection::as_str),
        ) else {
            return Err(Error::invalid_argument(
                "Doctrine DBAL cursor pagination requires a field-based cursor order.",
            ));
        };

        if has_order_by(&builder)? {
            return Err(Error::invalid_argument(
                "Doctrine DBAL cursor pagination owns ORDER BY. Remove the source QueryBuilder order and configure it with cursor()->orderBy().",
            ));
        }

        let forward = boundary.is_none_or(CursorBoundary::points_forward);
        if let Some(boundary) = boundary {
            restrict_to_boundary(&mut builder, fields, direction, boundary)?;
        }

        let query_direction = if forward {
            direction
        } else if direction == "ASC" {
            "DESC"
        } else {
            "ASC"
        };
        for field in fields {
            builder.add_order_by(field, Some(query_direction));
        }

        builder.set_first_result(0).set_max_results(Some(limit + 1));
        let mut items = fetch_all_associative(&builder)?;

        let has_extra = items.len() > usize::try_from(limit).unwrap_or(0);
        if has_extra {
            items.pop();
        }
        if !forward {
            items.reverse();
        }

        let result_fields: Vec<&str> = fields
            .iter()
            .map(|field| {
                field
                    .rsplit_once('.')
                    .map_or(field.as_str(), |(_, column)| column)
            })
            .collect();
        let tuples = items
            .iter()
            .map(|item| extract_cursor_values(item, &result_fields))
            .collect::<Result<Vec<_>>>()?;
        assert_unique_tuples(&tuples)?;
        let first_cursor = tuples.first().cloned();
        let last_cursor = tuples.last().cloned();

        let (next, previous, has_next) = if forward {
            let has_next = has_extra;
            let previous = boundary.and(first_cursor).map(CursorBoundary::backward);
            let next = last_cursor.filter(|_| has_next).map(CursorBoundary::new);
            (next, previous, has_next)
        } else {
            let has_next = !items.is_empty();
            let next = last_cursor.map(CursorBoundary::new);
            let previous = first_cursor
                .filter(|_| has_extra)
                .map(CursorBoundary::backward);
            (next, previous, has_next)
        };

        Ok(CursorSlice::new(items, next, previous, has_next))
    }
}
