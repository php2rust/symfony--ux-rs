//! `CallablePaginationAdapter`: wraps user callbacks for slicing and
//! counting. Unlike other adapters, this one is made per use (never
//! auto-discovered), because it holds closure state.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Adapter/CallablePaginationAdapter.php

#![expect(
    clippy::disallowed_types,
    reason = "a callback is shared (Arc), as PHP shares closures"
)]

use std::fmt;
use std::sync::Arc;

use php_value::Value;

use super::{LookaheadAdapterInterface, OffsetAdapterInterface, PaginationAdapterInterface};
use crate::{Error, Result};

/// `fn($offset, $limit) => items`.
pub type Slicer = Arc<dyn Fn(i64, i64) -> Result<Value> + Send + Sync>;

/// `fn() => total count`.
pub type Counter = Arc<dyn Fn() -> Result<Value> + Send + Sync>;

/// `CallablePaginationAdapter`.
#[derive(Clone)]
pub struct CallablePaginationAdapter {
    slicer: Slicer,
    counter: Counter,
}

impl fmt::Debug for CallablePaginationAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CallablePaginationAdapter")
            .finish_non_exhaustive()
    }
}

/// The slicer's result as a list of items.
fn items(result: Value) -> Result<Vec<Value>> {
    match result {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        _ => Err(Error::runtime("Slicer callback must return an array.")),
    }
}

impl CallablePaginationAdapter {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Adapter\\CallablePaginationAdapter";

    /// `new CallablePaginationAdapter($slicer, $counter)`.
    pub fn new(
        slicer: impl Fn(i64, i64) -> Result<Value> + Send + Sync + 'static,
        counter: impl Fn() -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        Self {
            slicer: Arc::new(slicer),
            counter: Arc::new(counter),
        }
    }
}

impl PaginationAdapterInterface for CallablePaginationAdapter {
    /// Never auto-discovered: the Paginator service makes it directly.
    fn supports(&self, _source: &Value) -> bool {
        false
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
}

impl OffsetAdapterInterface for CallablePaginationAdapter {
    fn slice(&self, _source: &Value, offset: i64, limit: i64) -> Result<Vec<Value>> {
        items((self.slicer)(offset, limit)?)
    }

    fn count(&self, _source: &Value) -> Result<i64> {
        match (self.counter)()? {
            Value::Int(count) if count >= 0 => Ok(count),
            other => Err(Error::runtime(format!(
                "Counter callback must return a non-negative integer, got \"{}\".",
                other.debug_type()
            ))),
        }
    }
}

impl LookaheadAdapterInterface for CallablePaginationAdapter {
    fn slice_with_lookahead(
        &self,
        _source: &Value,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Value>, bool)> {
        let mut items = items((self.slicer)(offset, limit.saturating_add(1))?)?;
        let has_more = i64::try_from(items.len()).unwrap_or(i64::MAX) > limit;
        if has_more {
            items.pop();
        }
        Ok((items, has_more))
    }
}
