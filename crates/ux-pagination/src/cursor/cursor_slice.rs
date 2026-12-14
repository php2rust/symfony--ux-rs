//! `CursorSlice`: what a cursor adapter gives for one page.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Cursor/CursorSlice.php

use php_value::Value;

use super::CursorBoundary;

/// `CursorSlice`.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorSlice {
    /// `$items`.
    pub items: Vec<Value>,
    /// `$next`.
    pub next: Option<CursorBoundary>,
    /// `$previous`.
    pub previous: Option<CursorBoundary>,
    /// `$hasNext`.
    pub has_next: bool,
}

impl CursorSlice {
    /// `new CursorSlice($items, $next, $previous, $hasNext)`.
    pub const fn new(
        items: Vec<Value>,
        next: Option<CursorBoundary>,
        previous: Option<CursorBoundary>,
        has_next: bool,
    ) -> Self {
        Self {
            items,
            next,
            previous,
            has_next,
        }
    }

    /// `getItems()`.
    pub fn get_items(&self) -> &[Value] {
        &self.items
    }

    /// `getNextBoundary()`.
    pub const fn get_next_boundary(&self) -> Option<&CursorBoundary> {
        self.next.as_ref()
    }

    /// `getPreviousBoundary()`.
    pub const fn get_previous_boundary(&self) -> Option<&CursorBoundary> {
        self.previous.as_ref()
    }

    /// `hasNext()`.
    pub const fn has_next(&self) -> bool {
        self.has_next
    }
}
