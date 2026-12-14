//! `Pagination`: the result of offset pagination (numbered pages), with
//! lazily loaded items and total.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Pagination.php

#![expect(
    clippy::disallowed_types,
    reason = "a total callable is shared (Arc), as PHP shares closures"
)]

use std::sync::{Arc, Mutex};
use std::{fmt, vec};

use php_value::{PhpArray, Value};

use crate::adapter::{LOOKAHEAD_ADAPTER_INTERFACE, OFFSET_ADAPTER_INTERFACE, SharedAdapter};
use crate::navigation::{Navigation, NavigationMode, PaginationUrlGenerator};
use crate::pagination_info_formatter::PaginationInfoFormatter;
use crate::pagination_interface::{NumberedPaginationInterface, PaginationInterface};
use crate::sync::lock;
use crate::{Error, Result};

/// A callable that gives the total.
pub type TotalCallable = Arc<dyn Fn() -> Result<Value> + Send + Sync>;

/// `int|\Closure|null $total`: a known total, or a callable that gives
/// it.
#[derive(Clone)]
pub enum Total {
    /// A known total.
    Count(i64),
    /// A callable, called once.
    Callable(TotalCallable),
}

impl Total {
    /// A callable total.
    pub fn callable(callable: impl Fn() -> Result<Value> + Send + Sync + 'static) -> Self {
        Self::Callable(Arc::new(callable))
    }
}

impl fmt::Debug for Total {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(count) => f.debug_tuple("Count").field(count).finish(),
            Self::Callable(_) => f.write_str("Callable"),
        }
    }
}

/// The arguments of `new Pagination(...)`.
#[derive(Debug, Clone)]
pub struct PaginationArgs {
    /// `$source`.
    pub source: Value,
    /// `$adapter`.
    pub adapter: SharedAdapter,
    /// `$currentPage`.
    pub current_page: i64,
    /// `$perPage`.
    pub per_page: i64,
    /// `$paginationUrlGenerator`.
    pub pagination_url_generator: PaginationUrlGenerator,
    /// `$navigationMode` (sliding by default).
    pub navigation_mode: NavigationMode,
    /// `$navigationModeParameter` (5 by default).
    pub navigation_mode_parameter: i64,
    /// `$lookahead`.
    pub lookahead: bool,
    /// `$total`.
    pub total: Option<Total>,
    /// `$infoFormatter`.
    pub info_formatter: Option<PaginationInfoFormatter>,
    /// `$maxOffset` (100 000 by default).
    pub max_offset: i64,
    /// `$items`: preloaded items, for internal result mapping.
    pub items: Option<Vec<Value>>,
}

impl PaginationArgs {
    /// The required arguments, and the defaults of the others.
    pub fn new(
        source: Value,
        adapter: SharedAdapter,
        current_page: i64,
        per_page: i64,
        pagination_url_generator: PaginationUrlGenerator,
    ) -> Self {
        Self {
            source,
            adapter,
            current_page,
            per_page,
            pagination_url_generator,
            navigation_mode: NavigationMode::Sliding,
            navigation_mode_parameter: 5,
            lookahead: false,
            total: None,
            info_formatter: None,
            max_offset: 100_000,
            items: None,
        }
    }
}

/// What a `Pagination` loads once.
#[derive(Debug, Default, Clone)]
struct Cache {
    items: Option<Vec<Value>>,
    count: Option<i64>,
    has_more: Option<bool>,
}

/// `Pagination`.
#[derive(Debug)]
pub struct Pagination {
    args: PaginationArgs,
    offset: i64,
    cache: Mutex<Cache>,
    info_formatter: Mutex<Option<PaginationInfoFormatter>>,
}

/// `validateCount($count)`.
fn validate_count(count: i64) -> Result<i64> {
    if count < 0 {
        return Err(Error::invalid_argument(
            "Pagination count must be greater than or equal to 0.",
        ));
    }
    Ok(count)
}

impl Pagination {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Pagination";

    /// `new Pagination(...)`: use `PaginatorInterface::paginate()` or
    /// `PaginationBuilder` to make instances.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a page or size below 1, a size of
    /// `PHP_INT_MAX`, a negative total or maximum offset, or an adapter
    /// without the capability of the mode; `OffsetLimitExceededException`
    /// when the offset is above the maximum.
    pub fn new(mut args: PaginationArgs) -> Result<Self> {
        if args.current_page < 1 {
            return Err(Error::invalid_argument("currentPage must be >= 1."));
        }
        if let Some(Total::Count(total)) = args.total
            && total < 0
        {
            return Err(Error::invalid_argument(
                "Pagination total must be greater than or equal to 0.",
            ));
        }
        if args.per_page < 1 {
            return Err(Error::invalid_argument("perPage must be >= 1."));
        }
        if args.per_page == i64::MAX {
            return Err(Error::invalid_argument(
                "perPage must be less than PHP_INT_MAX.",
            ));
        }
        if args.max_offset < 0 {
            return Err(Error::invalid_argument("maxOffset must be >= 0."));
        }
        if args.lookahead && args.adapter.as_lookahead().is_none() {
            return Err(Error::invalid_argument(format!(
                "Lookahead pagination requires an adapter implementing \"{LOOKAHEAD_ADAPTER_INTERFACE}\"."
            )));
        }
        if !args.lookahead && args.adapter.as_offset().is_none() {
            return Err(Error::invalid_argument(format!(
                "Offset pagination requires an adapter implementing \"{OFFSET_ADAPTER_INTERFACE}\"."
            )));
        }

        let exceeded = || Error::OffsetLimitExceeded {
            page: args.current_page,
            per_page: args.per_page,
            maximum_offset: args.max_offset,
        };
        let page_index = args.current_page - 1;
        if page_index > i64::MAX / args.per_page {
            return Err(exceeded());
        }
        let offset = page_index * args.per_page;
        if offset > args.max_offset {
            return Err(exceeded());
        }
        let cache = Cache {
            items: args.items.take(),
            ..Cache::default()
        };
        let info_formatter = args.info_formatter.clone();
        Ok(Self {
            args,
            offset,
            cache: Mutex::new(cache),
            info_formatter: Mutex::new(info_formatter),
        })
    }

    /// `getIterator()`: the items of this page.
    pub fn get_iterator(&self) -> Result<vec::IntoIter<Value>> {
        Ok(self.get_items()?.into_iter())
    }

    /// `map($fn)`: a copy with each item transformed.
    pub fn map(&self, f: impl FnMut(Value) -> Value) -> Result<Self> {
        let items = self.get_items()?.into_iter().map(f).collect();
        self.with_items(items)
    }

    /// `getAbsoluteUrl($page)`: the URL with scheme and host.
    pub fn get_absolute_url(&self, page: i64) -> Result<String> {
        self.args.pagination_url_generator.get_absolute_url(page)
    }

    /// `throwOnOutOfRange()`.
    ///
    /// # Errors
    ///
    /// `OutOfRangePageException` when the page is out of range.
    pub fn throw_on_out_of_range(&self) -> Result<&Self> {
        if self.is_out_of_range()? {
            return Err(Error::OutOfRangePage {
                requested_page: self.args.current_page,
                last_page: self.get_total_pages()?.unwrap_or(1),
            });
        }
        Ok(self)
    }

    /// `getMetadata()`: the pagination metadata without items.
    pub fn get_metadata(&self) -> Result<PhpArray> {
        let mut meta = PhpArray::new();
        meta.insert("current_page", Value::Int(self.args.current_page));
        meta.insert("per_page", Value::Int(self.args.per_page));
        meta.insert("has_next", Value::Bool(self.has_next()?));
        meta.insert("has_previous", Value::Bool(self.has_previous()?));
        if let Some(total) = self.get_total_items()? {
            meta.insert("total_items", Value::Int(total));
            meta.insert(
                "total_pages",
                Value::Int(self.get_total_pages()?.unwrap_or(1)),
            );
        }
        Ok(meta)
    }

    /// `getLinks()`: first, last, prev and next URLs.
    pub fn get_links(&self) -> Result<PhpArray> {
        let url = |url: Option<String>| url.map_or(Value::Null, |u| Value::from(u.as_str()));
        let mut links = PhpArray::new();
        links.insert("first", Value::from(self.get_first_url()?.as_str()));
        links.insert("last", url(self.get_last_url()?));
        links.insert("prev", url(self.get_previous_url()?));
        links.insert("next", url(self.get_next_url()?));
        Ok(links)
    }

    /// `fetchItems()`.
    fn fetch_items(&self) -> Result<Vec<Value>> {
        let adapter = &self.args.adapter;
        if self.args.lookahead {
            if let Some(adapter) = adapter.as_lookahead() {
                let (items, has_more) = adapter.slice_with_lookahead(
                    &self.args.source,
                    self.offset,
                    self.args.per_page,
                )?;
                lock(&self.cache).has_more = Some(has_more);
                return Ok(items);
            }
        } else if let Some(adapter) = adapter.as_offset() {
            return adapter.slice(&self.args.source, self.offset, self.args.per_page);
        }
        // the constructor checked the capability of the mode
        Ok(Vec::new())
    }

    /// `withItems($items)`.
    fn with_items(&self, items: Vec<Value>) -> Result<Self> {
        let mut args = self.args.clone();
        args.items = Some(items);
        args.info_formatter.clone_from(&lock(&self.info_formatter));
        let pagination = Self::new(args)?;
        {
            let cache = lock(&self.cache);
            let mut new_cache = lock(&pagination.cache);
            new_cache.count = cache.count;
            new_cache.has_more = cache.has_more;
        }
        Ok(pagination)
    }
}

impl PaginationInterface for Pagination {
    fn as_numbered(&self) -> Option<&dyn NumberedPaginationInterface> {
        Some(self)
    }

    fn get_items(&self) -> Result<Vec<Value>> {
        if let Some(items) = &lock(&self.cache).items {
            return Ok(items.clone());
        }
        let items = self.fetch_items()?;
        lock(&self.cache).items = Some(items.clone());
        Ok(items)
    }

    fn count(&self) -> Result<i64> {
        Ok(i64::try_from(self.get_items()?.len()).unwrap_or(i64::MAX))
    }

    fn get_items_per_page(&self) -> i64 {
        self.args.per_page
    }

    fn has_next(&self) -> Result<bool> {
        if self.args.lookahead {
            if lock(&self.cache).has_more.is_none() {
                // Force item fetch, which also resolves the lookahead flag
                self.get_items()?;
            }
            return Ok(lock(&self.cache).has_more.unwrap_or(false));
        }
        Ok(self
            .get_total_pages()?
            .is_some_and(|total_pages| self.args.current_page < total_pages))
    }

    fn has_previous(&self) -> Result<bool> {
        Ok(self.args.current_page > 1)
    }

    fn get_next_url(&self) -> Result<Option<String>> {
        if !self.has_next()? {
            return Ok(None);
        }
        self.get_url(self.args.current_page + 1).map(Some)
    }

    fn get_previous_url(&self) -> Result<Option<String>> {
        if !self.has_previous()? {
            return Ok(None);
        }
        self.get_url(self.args.current_page - 1).map(Some)
    }

    fn get_info(&self) -> Result<String> {
        let formatter = lock(&self.info_formatter)
            .get_or_insert_with(PaginationInfoFormatter::default)
            .clone();
        formatter.format(self)
    }

    fn json_serialize(&self) -> Result<PhpArray> {
        let mut json = PhpArray::new();
        json.insert("items", Value::Array(PhpArray::list(self.get_items()?)));
        for (key, value) in self.get_metadata()?.iter() {
            json.insert(key.clone(), value.clone());
        }
        json.insert("links", Value::Array(self.get_links()?));
        Ok(json)
    }
}

impl NumberedPaginationInterface for Pagination {
    fn get_current_page(&self) -> i64 {
        self.args.current_page
    }

    fn get_page_parameter_name(&self) -> String {
        self.args
            .pagination_url_generator
            .get_query_parameter_name()
            .to_owned()
    }

    fn get_total_items(&self) -> Result<Option<i64>> {
        if self.args.lookahead {
            return Ok(None);
        }
        let cached = lock(&self.cache).count;
        if let Some(count) = cached {
            return Ok(Some(count));
        }
        let total = match &self.args.total {
            Some(Total::Count(total)) => validate_count(*total)?,
            Some(Total::Callable(callable)) => match callable()? {
                Value::Int(total) => validate_count(total)?,
                other => {
                    return Err(Error::invalid_argument(format!(
                        "Total callable must return an int, got \"{}\".",
                        other.debug_type()
                    )));
                }
            },
            None => match self.args.adapter.as_offset() {
                Some(adapter) => validate_count(adapter.count(&self.args.source)?)?,
                // the constructor checked the capability outside lookahead mode
                None => 0,
            },
        };
        lock(&self.cache).count = Some(total);
        Ok(Some(total))
    }

    fn get_total_pages(&self) -> Result<Option<i64>> {
        let Some(total) = self.get_total_items()? else {
            return Ok(None);
        };
        if total == 0 {
            return Ok(Some(1));
        }
        let per_page = self.args.per_page;
        Ok(Some(total / per_page + i64::from(total % per_page != 0)))
    }

    fn get_first_item_number(&self) -> Result<Option<i64>> {
        if self.count()? == 0 {
            return Ok(None);
        }
        Ok(Some((self.args.current_page - 1) * self.args.per_page + 1))
    }

    fn get_last_item_number(&self) -> Result<Option<i64>> {
        let Some(first) = self.get_first_item_number()? else {
            return Ok(None);
        };
        Ok(Some(first + self.count()? - 1))
    }

    fn get_url(&self, page: i64) -> Result<String> {
        self.args.pagination_url_generator.get_url(page)
    }

    fn get_first_url(&self) -> Result<String> {
        self.get_url(1)
    }

    fn get_last_url(&self) -> Result<Option<String>> {
        self.get_total_pages()?
            .map_or(Ok(None), |total_pages| self.get_url(total_pages).map(Some))
    }

    fn get_pages(&self) -> Result<Navigation> {
        Navigation::new(
            self.args.current_page,
            self.get_total_pages()?,
            self.args.pagination_url_generator.clone(),
            self.args.navigation_mode,
            self.args.navigation_mode_parameter,
        )
    }

    fn is_first(&self) -> bool {
        self.args.current_page == 1
    }

    fn is_last(&self) -> Result<bool> {
        Ok(!self.has_next()?)
    }

    fn is_out_of_range(&self) -> Result<bool> {
        Ok(self
            .get_total_pages()?
            .is_some_and(|total_pages| self.args.current_page > total_pages))
    }
}
