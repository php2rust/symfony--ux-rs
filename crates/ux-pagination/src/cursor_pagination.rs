//! `CursorPagination`: the result of cursor pagination (keyset), with
//! lazily loaded items and signed cursors.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/CursorPagination.php

#![expect(
    clippy::disallowed_types,
    reason = "the codec is a shared service (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex};
use std::vec;

use php_value::{PhpArray, Value};

use crate::adapter::{CURSOR_ADAPTER_INTERFACE, SharedAdapter};
use crate::cursor::{CursorBoundary, CursorCodecInterface, CursorOrder};
use crate::navigation::PaginationUrlGenerator;
use crate::pagination_info_formatter::PaginationInfoFormatter;
use crate::pagination_interface::{CursorPaginationInterface, PaginationInterface};
use crate::sync::lock;
use crate::{Error, Result};

/// A shared cursor codec.
pub type SharedCursorCodec = Arc<dyn CursorCodecInterface>;

/// The arguments of `new CursorPagination(...)`.
#[derive(Debug, Clone)]
pub struct CursorPaginationArgs {
    /// `$source`.
    pub source: Value,
    /// `$adapter`: a cursor adapter.
    pub adapter: SharedAdapter,
    /// `$cursor`.
    pub cursor: Option<String>,
    /// `$perPage`.
    pub per_page: i64,
    /// `$order`.
    pub order: CursorOrder,
    /// `$cursorCodec`.
    pub cursor_codec: SharedCursorCodec,
    /// `$context`.
    pub context: String,
    /// `$paginationUrlGenerator`.
    pub pagination_url_generator: PaginationUrlGenerator,
    /// `$infoFormatter`.
    pub info_formatter: Option<PaginationInfoFormatter>,
    /// `$items`: preloaded items, for internal result mapping.
    pub items: Option<Vec<Value>>,
    /// `$boundary`.
    pub boundary: Option<CursorBoundary>,
}

impl CursorPaginationArgs {
    /// The required arguments, and the defaults of the others.
    #[expect(
        clippy::too_many_arguments,
        reason = "the required parameters of upstream's constructor"
    )]
    pub fn new(
        source: Value,
        adapter: SharedAdapter,
        cursor: Option<&str>,
        per_page: i64,
        order: CursorOrder,
        cursor_codec: SharedCursorCodec,
        context: &str,
        pagination_url_generator: PaginationUrlGenerator,
    ) -> Self {
        Self {
            source,
            adapter,
            cursor: cursor.map(str::to_owned),
            per_page,
            order,
            cursor_codec,
            context: context.to_owned(),
            pagination_url_generator,
            info_formatter: None,
            items: None,
            boundary: None,
        }
    }
}

/// What a `CursorPagination` loads once.
#[derive(Debug, Default, Clone)]
struct Cache {
    items: Option<Vec<Value>>,
    next_cursor: Option<String>,
    previous_cursor: Option<String>,
    has_next: Option<bool>,
    fetched: bool,
}

/// `CursorPagination`.
#[derive(Debug)]
pub struct CursorPagination {
    args: CursorPaginationArgs,
    cache: Mutex<Cache>,
    info_formatter: Mutex<Option<PaginationInfoFormatter>>,
}

impl CursorPagination {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\CursorPagination";

    /// `new CursorPagination(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a size below 1 or of `PHP_INT_MAX`,
    /// or an adapter that is not a cursor adapter.
    pub fn new(mut args: CursorPaginationArgs) -> Result<Self> {
        if args.per_page < 1 {
            return Err(Error::invalid_argument("perPage must be >= 1."));
        }
        if args.per_page == i64::MAX {
            return Err(Error::invalid_argument(
                "perPage must be less than PHP_INT_MAX.",
            ));
        }
        if args.adapter.as_cursor().is_none() {
            // PHP's type check of the `CursorAdapterInterface $adapter` parameter
            return Err(Error::Thrown {
                class: "TypeError".to_owned(),
                message: format!(
                    "{}::__construct(): Argument #2 ($adapter) must be of type {CURSOR_ADAPTER_INTERFACE}",
                    Self::CLASS
                ),
            });
        }
        let items = args.items.take();
        let cache = Cache {
            fetched: items.is_some(),
            items,
            ..Cache::default()
        };
        let info_formatter = args.info_formatter.clone();
        Ok(Self {
            args,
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

    /// `getLinks()`: prev and next URLs.
    pub fn get_links(&self) -> Result<PhpArray> {
        let url = |url: Option<String>| url.map_or(Value::Null, |u| Value::from(u.as_str()));
        let mut links = PhpArray::new();
        links.insert("prev", url(self.get_previous_url()?));
        links.insert("next", url(self.get_next_url()?));
        Ok(links)
    }

    /// `ensureFetched()`: the cache, filled.
    fn ensure_fetched(&self) -> Result<Cache> {
        {
            let cache = lock(&self.cache);
            if cache.fetched {
                return Ok(cache.clone());
            }
        }
        let args = &self.args;
        let order_fingerprint = args.order.get_fingerprint();
        let mut boundary = args.boundary.clone();
        if boundary.is_none()
            && let Some(cursor) = &args.cursor
        {
            let decoded = args
                .cursor_codec
                .decode(cursor, &order_fingerprint, &args.context)
                .map_err(|exception| {
                    if exception.is_instance_of("InvalidArgumentException") {
                        Error::invalid_cursor(exception.message(), Some(exception))
                    } else {
                        exception
                    }
                })?;
            boundary = Some(CursorBoundary {
                values: decoded.values,
                forward: decoded.forward,
            });
        }

        let Some(adapter) = args.adapter.as_cursor() else {
            // the constructor checked the adapter
            return Ok(Cache::default());
        };
        let result = adapter.slice_with_cursor(
            &args.source,
            boundary.as_ref(),
            args.per_page,
            &args.order,
        )?;
        let encode = |boundary: Option<&CursorBoundary>| -> Result<Option<String>> {
            boundary
                .map(|b| {
                    args.cursor_codec.encode(
                        &b.values,
                        b.forward,
                        &order_fingerprint,
                        &args.context,
                    )
                })
                .transpose()
        };
        let cache = Cache {
            next_cursor: encode(result.next.as_ref())?,
            previous_cursor: encode(result.previous.as_ref())?,
            has_next: Some(result.has_next),
            items: Some(result.items),
            fetched: true,
        };
        *lock(&self.cache) = cache.clone();
        Ok(cache)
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
            new_cache.next_cursor.clone_from(&cache.next_cursor);
            new_cache.previous_cursor.clone_from(&cache.previous_cursor);
            new_cache.has_next = cache.has_next;
        }
        Ok(pagination)
    }
}

impl PaginationInterface for CursorPagination {
    fn as_cursor(&self) -> Option<&dyn CursorPaginationInterface> {
        Some(self)
    }

    fn get_items(&self) -> Result<Vec<Value>> {
        Ok(self.ensure_fetched()?.items.unwrap_or_default())
    }

    fn count(&self) -> Result<i64> {
        Ok(i64::try_from(self.get_items()?.len()).unwrap_or(i64::MAX))
    }

    fn get_items_per_page(&self) -> i64 {
        self.args.per_page
    }

    fn has_next(&self) -> Result<bool> {
        Ok(self.ensure_fetched()?.has_next.unwrap_or(false))
    }

    fn has_previous(&self) -> Result<bool> {
        Ok(self.get_previous_cursor()?.is_some())
    }

    fn get_next_url(&self) -> Result<Option<String>> {
        self.get_next_cursor()?
            .map_or(Ok(None), |next| self.get_cursor_url(&next).map(Some))
    }

    fn get_previous_url(&self) -> Result<Option<String>> {
        self.get_previous_cursor()?.map_or(Ok(None), |previous| {
            self.get_cursor_url(&previous).map(Some)
        })
    }

    fn get_info(&self) -> Result<String> {
        let formatter = lock(&self.info_formatter)
            .get_or_insert_with(PaginationInfoFormatter::default)
            .clone();
        formatter.format_cursor(self)
    }

    fn json_serialize(&self) -> Result<PhpArray> {
        let string = |s: Option<String>| s.map_or(Value::Null, |s| Value::from(s.as_str()));
        let mut json = PhpArray::new();
        json.insert("items", Value::Array(PhpArray::list(self.get_items()?)));
        json.insert("per_page", Value::Int(self.args.per_page));
        json.insert("cursor", string(self.args.cursor.clone()));
        json.insert("next_cursor", string(self.get_next_cursor()?));
        json.insert("previous_cursor", string(self.get_previous_cursor()?));
        json.insert("has_next", Value::Bool(self.has_next()?));
        json.insert("has_previous", Value::Bool(self.has_previous()?));
        json.insert("links", Value::Array(self.get_links()?));
        Ok(json)
    }
}

impl CursorPaginationInterface for CursorPagination {
    fn get_cursor(&self) -> Option<String> {
        self.args.cursor.clone()
    }

    fn get_next_cursor(&self) -> Result<Option<String>> {
        Ok(self.ensure_fetched()?.next_cursor)
    }

    fn get_previous_cursor(&self) -> Result<Option<String>> {
        Ok(self.ensure_fetched()?.previous_cursor)
    }

    fn get_cursor_url(&self, cursor: &str) -> Result<String> {
        self.args.pagination_url_generator.get_cursor_url(cursor)
    }
}
