//! `PaginatorInterface` and `Paginator`: the service that paginates any
//! source a registered adapter supports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/PaginatorInterface.php src/Paginator.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters are shared services (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::Value;
use symfony_http_foundation::request_stack::RequestStack;

use crate::adapter::callable_pagination_adapter::{Counter, Slicer};
use crate::adapter::{CallablePaginationAdapter, SharedAdapter};
use crate::cursor_pagination::SharedCursorCodec;
use crate::cursor_pagination_builder::{CursorPaginationBuilder, CursorPaginationBuilderArgs};
use crate::navigation::NavigationMode;
use crate::navigation::pagination_url_generator::SharedUrlGenerator;
use crate::pagination::Pagination;
use crate::pagination_builder::{PaginationBuilder, PaginationBuilderArgs};
use crate::pagination_info_formatter::PaginationInfoFormatter;
use crate::pagination_interface::NumberedPaginationInterface;
use crate::{Error, Result};

/// `PaginatorInterface::class`.
pub const PAGINATOR_INTERFACE: &str = "Symfony\\UX\\Pagination\\PaginatorInterface";

/// `PaginatorInterface`.
pub trait PaginatorInterface {
    /// `paginate($source, $page, $perPage)`: the page of the request when
    /// `page` is `None`.
    fn paginate(
        &self,
        source: Value,
        page: Option<i64>,
        per_page: Option<i64>,
    ) -> Result<Box<dyn NumberedPaginationInterface>>;

    /// `fromCallbacks($slice, $count)`.
    fn call_from_callbacks(&self, slice: Slicer, count: Counter) -> Result<PaginationBuilder>;

    /// `query($source)`.
    fn query(&self, source: Value) -> Result<PaginationBuilder>;

    /// `cursor($source)`.
    fn cursor(&self, source: Value) -> Result<CursorPaginationBuilder>;
}

/// The arguments of `new Paginator(...)`.
#[derive(Clone)]
pub struct PaginatorArgs {
    /// `$adapters` (the `ux_pagination.adapter` services).
    pub adapters: Vec<SharedAdapter>,
    /// `$requestStack`.
    pub request_stack: Option<RequestStack>,
    /// `$urlGenerator`.
    pub url_generator: Option<SharedUrlGenerator>,
    /// `$infoFormatter`.
    pub info_formatter: Option<PaginationInfoFormatter>,
    /// `$defaultPerPage` (20).
    pub default_per_page: i64,
    /// `$defaultPageParam` (`'page'`).
    pub default_page_param: String,
    /// `$defaultCursorParam` (`'cursor'`).
    pub default_cursor_param: String,
    /// `$cursorCodec`.
    pub cursor_codec: Option<SharedCursorCodec>,
    /// `$defaultMaxOffset` (100 000).
    pub default_max_offset: i64,
    /// `$defaultNavigationMode` (sliding).
    pub default_navigation_mode: NavigationMode,
    /// `$defaultNavigationSize` (5).
    pub default_navigation_size: i64,
}

impl fmt::Debug for PaginatorArgs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaginatorArgs")
            .field("adapters", &self.adapters)
            .field("default_per_page", &self.default_per_page)
            .field("default_page_param", &self.default_page_param)
            .field("default_cursor_param", &self.default_cursor_param)
            .field("default_max_offset", &self.default_max_offset)
            .finish_non_exhaustive()
    }
}

impl PaginatorArgs {
    /// `new Paginator($adapters)` with the defaults.
    pub fn new(adapters: Vec<SharedAdapter>) -> Self {
        Self {
            adapters,
            request_stack: None,
            url_generator: None,
            info_formatter: None,
            default_per_page: 20,
            default_page_param: "page".to_owned(),
            default_cursor_param: "cursor".to_owned(),
            cursor_codec: None,
            default_max_offset: 100_000,
            default_navigation_mode: NavigationMode::Sliding,
            default_navigation_size: 5,
        }
    }
}

/// `Paginator`.
#[derive(Debug, Clone)]
pub struct Paginator {
    args: PaginatorArgs,
}

impl Paginator {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Paginator";

    /// `new Paginator(...)`.
    pub const fn new(args: PaginatorArgs) -> Self {
        Self { args }
    }

    /// The builder arguments for `source`, with the paginator's defaults.
    fn builder_args(&self, source: Value, adapters: Vec<SharedAdapter>) -> PaginationBuilderArgs {
        let args = &self.args;
        PaginationBuilderArgs {
            request_stack: args.request_stack.clone(),
            url_generator: args.url_generator.clone(),
            info_formatter: args.info_formatter.clone(),
            default_per_page: args.default_per_page,
            default_page_param: args.default_page_param.clone(),
            default_cursor_param: args.default_cursor_param.clone(),
            default_max_offset: args.default_max_offset,
            default_navigation_mode: args.default_navigation_mode,
            default_navigation_size: args.default_navigation_size,
            ..PaginationBuilderArgs::new(source, adapters)
        }
    }

    /// `paginate($source, $page, $perPage)`: a `Pagination`.
    pub fn paginate(
        &self,
        source: Value,
        page: Option<i64>,
        per_page: Option<i64>,
    ) -> Result<Pagination> {
        Self::apply_per_page(self.query(source)?, per_page)?.paginate(page)
    }

    /// `fromCallbacks($slice, $count)`.
    pub fn call_from_callbacks(
        &self,
        slice: impl Fn(i64, i64) -> Result<Value> + Send + Sync + 'static,
        count: impl Fn() -> Result<Value> + Send + Sync + 'static,
    ) -> Result<PaginationBuilder> {
        let adapter: SharedAdapter = Arc::new(CallablePaginationAdapter::new(slice, count));
        PaginationBuilder::new(PaginationBuilderArgs {
            adapter: Some(adapter),
            ..self.builder_args(Value::Null, Vec::new())
        })
    }

    /// `query($source)`.
    pub fn query(&self, source: Value) -> Result<PaginationBuilder> {
        PaginationBuilder::new(self.builder_args(source, self.args.adapters.clone()))
    }

    /// `cursor($source)`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` without a cursor codec.
    pub fn cursor(&self, source: Value) -> Result<CursorPaginationBuilder> {
        let args = &self.args;
        let Some(codec) = &args.cursor_codec else {
            return Err(Error::runtime(
                "Cursor pagination requires a CursorCodecInterface configured with the application secret.",
            ));
        };
        CursorPaginationBuilder::new(CursorPaginationBuilderArgs {
            request_stack: args.request_stack.clone(),
            url_generator: args.url_generator.clone(),
            info_formatter: args.info_formatter.clone(),
            default_per_page: args.default_per_page,
            default_page_param: args.default_page_param.clone(),
            default_cursor_param: args.default_cursor_param.clone(),
            ..CursorPaginationBuilderArgs::new(source, args.adapters.clone(), codec.clone())
        })
    }

    /// `applyPerPage($builder, $perPage)`.
    fn apply_per_page(
        builder: PaginationBuilder,
        per_page: Option<i64>,
    ) -> Result<PaginationBuilder> {
        let Some(per_page) = per_page else {
            return Ok(builder);
        };
        if per_page < 1 {
            return Err(Error::invalid_argument("perPage must be >= 1."));
        }
        builder.per_page(per_page)
    }
}

impl PaginatorInterface for Paginator {
    fn paginate(
        &self,
        source: Value,
        page: Option<i64>,
        per_page: Option<i64>,
    ) -> Result<Box<dyn NumberedPaginationInterface>> {
        Ok(Box::new(Self::paginate(self, source, page, per_page)?))
    }

    fn call_from_callbacks(&self, slice: Slicer, count: Counter) -> Result<PaginationBuilder> {
        Self::call_from_callbacks(
            self,
            move |offset, limit| slice(offset, limit),
            move || count(),
        )
    }

    fn query(&self, source: Value) -> Result<PaginationBuilder> {
        Self::query(self, source)
    }

    fn cursor(&self, source: Value) -> Result<CursorPaginationBuilder> {
        Self::cursor(self, source)
    }
}
