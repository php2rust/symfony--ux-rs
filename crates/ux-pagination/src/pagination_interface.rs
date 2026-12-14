//! `PaginationInterface`, `NumberedPaginationInterface` and
//! `CursorPaginationInterface`: the results a paginator gives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/PaginationInterface.php src/NumberedPaginationInterface.php src/CursorPaginationInterface.php

use php_value::{PhpArray, Value};

use crate::Result;
use crate::navigation::Navigation;

/// `PaginationInterface::class`.
pub const PAGINATION_INTERFACE: &str = "Symfony\\UX\\Pagination\\PaginationInterface";

/// `NumberedPaginationInterface::class`.
pub const NUMBERED_PAGINATION_INTERFACE: &str =
    "Symfony\\UX\\Pagination\\NumberedPaginationInterface";

/// `CursorPaginationInterface::class`.
pub const CURSOR_PAGINATION_INTERFACE: &str = "Symfony\\UX\\Pagination\\CursorPaginationInterface";

/// `PaginationInterface` (`\Countable`, `\IteratorAggregate`,
/// `\JsonSerializable`).
///
/// [`Self::as_numbered`] and [`Self::as_cursor`] stand for PHP's
/// `instanceof NumberedPaginationInterface` and `instanceof
/// CursorPaginationInterface`.
pub trait PaginationInterface {
    /// `$this instanceof NumberedPaginationInterface`.
    fn as_numbered(&self) -> Option<&dyn NumberedPaginationInterface> {
        None
    }

    /// `$this instanceof CursorPaginationInterface`.
    fn as_cursor(&self) -> Option<&dyn CursorPaginationInterface> {
        None
    }

    /// `getItems()`.
    fn get_items(&self) -> Result<Vec<Value>>;

    /// `count()`: the number of items on this page.
    fn count(&self) -> Result<i64>;

    /// `isEmpty()`.
    fn is_empty(&self) -> Result<bool> {
        Ok(self.count()? == 0)
    }

    /// `getItemsPerPage()`.
    fn get_items_per_page(&self) -> i64;

    /// `hasNext()`.
    fn has_next(&self) -> Result<bool>;

    /// `hasPrevious()`.
    fn has_previous(&self) -> Result<bool>;

    /// `getNextUrl()`.
    fn get_next_url(&self) -> Result<Option<String>>;

    /// `getPreviousUrl()`.
    fn get_previous_url(&self) -> Result<Option<String>>;

    /// `getInfo()`.
    fn get_info(&self) -> Result<String>;

    /// `jsonSerialize()`.
    fn json_serialize(&self) -> Result<PhpArray>;
}

/// `NumberedPaginationInterface`.
pub trait NumberedPaginationInterface: PaginationInterface {
    /// `getCurrentPage()`.
    fn get_current_page(&self) -> i64;

    /// `getPageParameterName()`.
    fn get_page_parameter_name(&self) -> String;

    /// `getTotalItems()`: `None` when the total is unknown.
    fn get_total_items(&self) -> Result<Option<i64>>;

    /// `getTotalPages()`: `None` when the total is unknown.
    fn get_total_pages(&self) -> Result<Option<i64>>;

    /// `getFirstItemNumber()`.
    fn get_first_item_number(&self) -> Result<Option<i64>>;

    /// `getLastItemNumber()`.
    fn get_last_item_number(&self) -> Result<Option<i64>>;

    /// `getUrl($page)`.
    fn get_url(&self, page: i64) -> Result<String>;

    /// `getFirstUrl()`.
    fn get_first_url(&self) -> Result<String>;

    /// `getLastUrl()`.
    fn get_last_url(&self) -> Result<Option<String>>;

    /// `getPages()`.
    fn get_pages(&self) -> Result<Navigation>;

    /// `isFirst()`.
    fn is_first(&self) -> bool;

    /// `isLast()`.
    fn is_last(&self) -> Result<bool>;

    /// `isOutOfRange()`.
    fn is_out_of_range(&self) -> Result<bool>;
}

/// `CursorPaginationInterface`.
pub trait CursorPaginationInterface: PaginationInterface {
    /// `getCursor()`.
    fn get_cursor(&self) -> Option<String>;

    /// `getNextCursor()`.
    fn get_next_cursor(&self) -> Result<Option<String>>;

    /// `getPreviousCursor()`.
    fn get_previous_cursor(&self) -> Result<Option<String>>;

    /// `getCursorUrl($cursor)`.
    fn get_cursor_url(&self, cursor: &str) -> Result<String>;
}
