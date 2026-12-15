//! The adapter interfaces (`Symfony\UX\Pagination\Adapter\*Interface`)
//! and the built-in adapters.
//!
//! PHP checks an adapter's capabilities with `instanceof`; here an adapter
//! gives them with [`PaginationAdapterInterface::as_offset`],
//! [`PaginationAdapterInterface::as_lookahead`] and
//! [`PaginationAdapterInterface::as_cursor`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Adapter/PaginationAdapterInterface.php src/Adapter/OffsetAdapterInterface.php src/Adapter/LookaheadAdapterInterface.php src/Adapter/CursorAdapterInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "an adapter is a shared service (Arc), as PHP shares objects"
)]

pub mod array_pagination_adapter;
pub mod callable_pagination_adapter;
pub mod cursor_values;
#[cfg(feature = "doctrine-dbal")]
pub mod dbal_query_builder_object;
#[cfg(feature = "doctrine-dbal")]
pub mod doctrine_dbal_adapter;
#[cfg(feature = "doctrine-orm")]
pub mod doctrine_orm_adapter;
#[cfg(feature = "doctrine-dbal")]
mod run_now;

use std::fmt;
use std::sync::Arc;

pub use array_pagination_adapter::ArrayPaginationAdapter;
pub use callable_pagination_adapter::CallablePaginationAdapter;
#[cfg(feature = "doctrine-dbal")]
pub use doctrine_dbal_adapter::DoctrineDbalAdapter;
#[cfg(feature = "doctrine-orm")]
pub use doctrine_orm_adapter::DoctrineOrmAdapter;
use php_value::Value;

use crate::Result;
use crate::cursor::{CursorBoundary, CursorOrder, CursorSlice};

/// `PaginationAdapterInterface::class`.
pub const PAGINATION_ADAPTER_INTERFACE: &str =
    "Symfony\\UX\\Pagination\\Adapter\\PaginationAdapterInterface";

/// `OffsetAdapterInterface::class`.
pub const OFFSET_ADAPTER_INTERFACE: &str =
    "Symfony\\UX\\Pagination\\Adapter\\OffsetAdapterInterface";

/// `LookaheadAdapterInterface::class`.
pub const LOOKAHEAD_ADAPTER_INTERFACE: &str =
    "Symfony\\UX\\Pagination\\Adapter\\LookaheadAdapterInterface";

/// `CursorAdapterInterface::class`.
pub const CURSOR_ADAPTER_INTERFACE: &str =
    "Symfony\\UX\\Pagination\\Adapter\\CursorAdapterInterface";

/// A shared adapter.
pub type SharedAdapter = Arc<dyn PaginationAdapterInterface>;

/// `PaginationAdapterInterface` (tag `ux_pagination.adapter`).
pub trait PaginationAdapterInterface: fmt::Debug + Send + Sync {
    /// `supports($source)`.
    fn supports(&self, source: &Value) -> bool;

    /// `$adapter::class`.
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    /// `$this` when it implements `OffsetAdapterInterface`.
    fn as_offset(&self) -> Option<&dyn OffsetAdapterInterface> {
        None
    }

    /// `$this` when it implements `LookaheadAdapterInterface`.
    fn as_lookahead(&self) -> Option<&dyn LookaheadAdapterInterface> {
        None
    }

    /// `$this` when it implements `CursorAdapterInterface`.
    fn as_cursor(&self) -> Option<&dyn CursorAdapterInterface> {
        None
    }
}

/// `OffsetAdapterInterface`.
pub trait OffsetAdapterInterface: PaginationAdapterInterface {
    /// `slice($source, $offset, $limit)`.
    fn slice(&self, source: &Value, offset: i64, limit: i64) -> Result<Vec<Value>>;

    /// `count($source)`.
    fn count(&self, source: &Value) -> Result<i64>;
}

/// `LookaheadAdapterInterface`.
pub trait LookaheadAdapterInterface: PaginationAdapterInterface {
    /// `sliceWithLookahead($source, $offset, $limit)`: the items and
    /// whether more follow.
    fn slice_with_lookahead(
        &self,
        source: &Value,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Value>, bool)>;
}

/// `CursorAdapterInterface`.
pub trait CursorAdapterInterface: PaginationAdapterInterface {
    /// `resolveCursorOrder($source, $fields, $direction)`.
    fn resolve_cursor_order(
        &self,
        source: &Value,
        fields: Option<&[String]>,
        direction: Option<&str>,
    ) -> Result<CursorOrder>;

    /// `getCursorContext($source, $context)`.
    fn get_cursor_context(&self, source: &Value, context: Option<&str>) -> Result<String>;

    /// `sliceWithCursor($source, $boundary, $limit, $order)`.
    fn slice_with_cursor(
        &self,
        source: &Value,
        boundary: Option<&CursorBoundary>,
        limit: i64,
        order: &CursorOrder,
    ) -> Result<CursorSlice>;
}
