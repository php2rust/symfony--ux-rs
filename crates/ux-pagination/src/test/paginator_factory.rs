//! `PaginatorFactory`: a `Paginator` for unit tests, with the array
//! adapter, a request stack and a cursor codec.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Test/PaginatorFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "the adapter and codec are shared services (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::Handle;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;

use crate::adapter::{ArrayPaginationAdapter, SharedAdapter};
use crate::cursor::CursorCodec;
use crate::cursor_pagination::SharedCursorCodec;
use crate::navigation::pagination_url_generator::SharedUrlGenerator;
use crate::paginator::{Paginator, PaginatorArgs};
use crate::{Error, Result};

/// The cursor secret when none is given.
const DEFAULT_CURSOR_SECRET: &str = "symfony-ux-pagination-test-secret";

/// The arguments of `PaginatorFactory::create(...)`.
#[derive(Clone)]
pub struct PaginatorFactoryArgs {
    /// `$request`.
    pub request: Option<Request>,
    /// `$requestStack`.
    pub request_stack: Option<RequestStack>,
    /// `$urlGenerator`.
    pub url_generator: Option<SharedUrlGenerator>,
    /// `$defaultPerPage` (20).
    pub default_per_page: i64,
    /// `$defaultPageParam` (`'page'`).
    pub default_page_param: String,
    /// `$defaultCursorParam` (`'cursor'`).
    pub default_cursor_param: String,
    /// `$cursorSecret`, a `#[\SensitiveParameter]`.
    pub cursor_secret: String,
    /// `$defaultMaxOffset` (100 000).
    pub default_max_offset: i64,
}

impl fmt::Debug for PaginatorFactoryArgs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaginatorFactoryArgs")
            .field("default_per_page", &self.default_per_page)
            .field("default_page_param", &self.default_page_param)
            .field("default_cursor_param", &self.default_cursor_param)
            .field("cursor_secret", &"Object(SensitiveParameterValue)")
            .field("default_max_offset", &self.default_max_offset)
            .finish_non_exhaustive()
    }
}

impl Default for PaginatorFactoryArgs {
    fn default() -> Self {
        Self {
            request: None,
            request_stack: None,
            url_generator: None,
            default_per_page: 20,
            default_page_param: "page".to_owned(),
            default_cursor_param: "cursor".to_owned(),
            cursor_secret: DEFAULT_CURSOR_SECRET.to_owned(),
            default_max_offset: 100_000,
        }
    }
}

/// `PaginatorFactory`.
#[derive(Debug, Clone, Copy)]
pub struct PaginatorFactory;

impl PaginatorFactory {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Test\\PaginatorFactory";

    /// `PaginatorFactory::create(...)`: pushes `request` (or `GET /` when
    /// the stack is empty) on the request stack.
    pub fn create(args: PaginatorFactoryArgs) -> Result<Paginator> {
        let request_stack = args.request_stack.unwrap_or_else(|| RequestStack::new([]));
        if let Some(request) = args.request {
            request_stack.push(Handle::new(request));
        } else if request_stack.get_current_request().is_none() {
            let request = Request::create("/").map_err(|e| Error::Thrown {
                class: e.class().name().to_owned(),
                message: e.message().to_string_lossy().into_owned(),
            })?;
            request_stack.push(Handle::new(request));
        }

        let codec: SharedCursorCodec = Arc::new(CursorCodec::new(args.cursor_secret)?);
        let adapter: SharedAdapter = Arc::new(ArrayPaginationAdapter::new());
        Ok(Paginator::new(PaginatorArgs {
            request_stack: Some(request_stack),
            url_generator: args.url_generator,
            default_per_page: args.default_per_page,
            default_page_param: args.default_page_param,
            default_cursor_param: args.default_cursor_param,
            cursor_codec: Some(codec),
            default_max_offset: args.default_max_offset,
            ..PaginatorArgs::new(vec![adapter])
        }))
    }
}
