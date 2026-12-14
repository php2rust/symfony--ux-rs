//! `ArrayPaginationAdapter`: the built-in adapter for PHP arrays, with
//! offset, lookahead and cursor pagination.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Adapter/ArrayPaginationAdapter.php

use php_value::{PhpArray, Value};

use super::cursor_values::{assert_unique_tuples, compare_tuples, extract_cursor_values};
use super::{
    CursorAdapterInterface, LookaheadAdapterInterface, OffsetAdapterInterface,
    PaginationAdapterInterface,
};
use crate::cursor::{CursorBoundary, CursorDirection, CursorOrder, CursorSlice};
use crate::php::slice;
use crate::{Error, Result};

/// `ArrayPaginationAdapter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ArrayPaginationAdapter;

/// The source as an array.
fn array(source: &Value) -> Result<&PhpArray> {
    match source {
        Value::Array(array) => Ok(array),
        _ => Err(Error::invalid_argument("Source must be an array.")),
    }
}

/// `array_pop($items)` when more than `limit` items were read.
fn pop_extra(items: &mut Vec<Value>, limit: i64) -> bool {
    let has_more = i64::try_from(items.len()).unwrap_or(i64::MAX) > limit;
    if has_more {
        items.pop();
    }
    has_more
}

/// `isAfterTuple($tuple, $values, $direction)`: whether an item tuple
/// comes after the cursor values in display order.
fn is_after_tuple(tuple: &[Value], values: &[Value], direction: CursorDirection) -> bool {
    let comparison = compare_tuples(tuple, values);
    match direction {
        CursorDirection::Asc => comparison > 0,
        CursorDirection::Desc => comparison < 0,
    }
}

impl ArrayPaginationAdapter {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Adapter\\ArrayPaginationAdapter";

    /// `new ArrayPaginationAdapter()`.
    pub const fn new() -> Self {
        Self
    }

    /// `resolveCursorFields($source, $cursorField)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a source that is not an array, no
    /// fields or an empty field.
    #[expect(
        clippy::unused_self,
        reason = "an instance method in PHP, which other adapters may override"
    )]
    pub fn resolve_cursor_fields<S: AsRef<str>>(
        self,
        source: &Value,
        cursor_field: &[S],
    ) -> Result<Vec<String>> {
        array(source)?;
        let fields: Vec<String> = cursor_field.iter().map(|f| f.as_ref().to_owned()).collect();
        if fields.is_empty() || fields.iter().any(String::is_empty) {
            return Err(Error::invalid_argument(
                "At least one non-empty cursor field is required.",
            ));
        }
        Ok(fields)
    }
}

impl PaginationAdapterInterface for ArrayPaginationAdapter {
    fn supports(&self, source: &Value) -> bool {
        matches!(source, Value::Array(_))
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

impl OffsetAdapterInterface for ArrayPaginationAdapter {
    fn slice(&self, source: &Value, offset: i64, limit: i64) -> Result<Vec<Value>> {
        Ok(slice(array(source)?.values().cloned(), offset, limit))
    }

    fn count(&self, source: &Value) -> Result<i64> {
        Ok(i64::try_from(array(source)?.len()).unwrap_or(i64::MAX))
    }
}

impl LookaheadAdapterInterface for ArrayPaginationAdapter {
    fn slice_with_lookahead(
        &self,
        source: &Value,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Value>, bool)> {
        let mut items = slice(
            array(source)?.values().cloned(),
            offset,
            limit.saturating_add(1),
        );
        let has_more = pop_extra(&mut items, limit);
        Ok((items, has_more))
    }
}

impl CursorAdapterInterface for ArrayPaginationAdapter {
    fn get_cursor_context(&self, source: &Value, context: Option<&str>) -> Result<String> {
        array(source)?;
        context.map(str::to_owned).ok_or_else(|| {
            Error::runtime("Cursor pagination requires an explicit context() for array sources.")
        })
    }

    fn resolve_cursor_order(
        &self,
        source: &Value,
        fields: Option<&[String]>,
        direction: Option<&str>,
    ) -> Result<CursorOrder> {
        let (Some(fields), Some(direction)) = (fields, direction) else {
            return Err(Error::invalid_argument(
                "Array cursor pagination requires an explicit orderBy().",
            ));
        };
        CursorOrder::by_fields(&self.resolve_cursor_fields(source, fields)?, direction)
    }

    fn slice_with_cursor(
        &self,
        source: &Value,
        boundary: Option<&CursorBoundary>,
        limit: i64,
        order: &CursorOrder,
    ) -> Result<CursorSlice> {
        let source = array(source)?;
        let (Some(cursor_fields), Some(direction)) = (order.get_fields(), order.get_direction())
        else {
            return Err(Error::invalid_argument(
                "Array cursor pagination requires a field-based cursor order.",
            ));
        };

        // Sort the source by cursor tuples in display order
        let mut sorted = source
            .values()
            .map(|item| Ok((extract_cursor_values(item, cursor_fields)?, item.clone())))
            .collect::<Result<Vec<_>>>()?;
        sorted.sort_by(|(a, _), (b, _)| {
            let comparison = compare_tuples(a, b);
            let comparison = match direction {
                CursorDirection::Asc => comparison,
                CursorDirection::Desc => -comparison,
            };
            comparison.cmp(&0)
        });
        let (tuples, sorted): (Vec<Vec<Value>>, Vec<Value>) = sorted.into_iter().unzip();

        assert_unique_tuples(&tuples)?;

        let boundary_of = |item: &Value, forward: bool| -> Result<CursorBoundary> {
            Ok(CursorBoundary {
                values: extract_cursor_values(item, cursor_fields)?,
                forward,
            })
        };

        let Some(boundary) = boundary else {
            let mut items = slice(sorted, 0, limit.saturating_add(1));
            let has_next = pop_extra(&mut items, limit);
            let next = match items.last() {
                Some(last) if has_next => Some(boundary_of(last, true)?),
                _ => None,
            };
            return Ok(CursorSlice::new(items, next, None, has_next));
        };

        let values = &boundary.values;
        if values.len() != cursor_fields.len() {
            return Err(Error::invalid_argument(
                "Cursor values count does not match cursor fields count.",
            ));
        }

        if boundary.forward {
            // Items strictly after the cursor values, in display order
            let start = tuples
                .iter()
                .position(|tuple| is_after_tuple(tuple, values, direction))
                .unwrap_or(sorted.len());
            let mut items = slice(
                sorted,
                i64::try_from(start).unwrap_or(i64::MAX),
                limit.saturating_add(1),
            );
            let has_next = pop_extra(&mut items, limit);
            let next = match items.last() {
                Some(last) if has_next => Some(boundary_of(last, true)?),
                _ => None,
            };
            let previous = match items.first() {
                Some(first) => Some(boundary_of(first, false)?),
                None => None,
            };
            return Ok(CursorSlice::new(items, next, previous, has_next));
        }

        // Backward: items strictly before the cursor values, keep the closest $limit
        let before: Vec<Value> = tuples
            .iter()
            .zip(sorted)
            .take_while(|(tuple, _)| {
                !is_after_tuple(tuple, values, direction) && compare_tuples(tuple, values) != 0
            })
            .map(|(_, item)| item)
            .collect();

        let limit_len = usize::try_from(limit).unwrap_or(usize::MAX);
        let has_previous = before.len() > limit_len;
        let items = if has_previous {
            before[before.len() - limit_len..].to_vec()
        } else {
            before
        };

        let next = match items.last() {
            Some(last) => Some(boundary_of(last, true)?),
            None => None,
        };
        let previous = match items.first() {
            Some(first) if has_previous => Some(boundary_of(first, false)?),
            _ => None,
        };
        let has_next = !items.is_empty();
        Ok(CursorSlice::new(items, next, previous, has_next))
    }
}
