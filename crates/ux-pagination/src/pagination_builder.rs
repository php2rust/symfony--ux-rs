//! `PaginationBuilder`: the immutable builder of offset pagination,
//! from `PaginatorInterface::query()` or `fromCallbacks()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/PaginationBuilder.php

use php_value::{PhpArray, Value};
use symfony_http_foundation::request_stack::RequestStack;

use crate::adapter::{LOOKAHEAD_ADAPTER_INTERFACE, OFFSET_ADAPTER_INTERFACE, SharedAdapter};
use crate::navigation::pagination_url_generator::{SharedUrlGenerator, UrlGeneratorArgs};
use crate::navigation::{NavigationMode, PaginationUrlGenerator};
use crate::pagination::{Pagination, PaginationArgs, Total};
use crate::pagination_info_formatter::PaginationInfoFormatter;
use crate::{Error, Result};

/// The arguments of `new PaginationBuilder(...)`.
#[derive(Clone)]
pub struct PaginationBuilderArgs {
    /// `$source`.
    pub source: Value,
    /// `$adapters`.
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
    /// `$adapter`: an explicit adapter, used without discovery.
    pub adapter: Option<SharedAdapter>,
    /// `$defaultCursorParam` (`'cursor'`).
    pub default_cursor_param: String,
    /// `$defaultMaxOffset` (100 000).
    pub default_max_offset: i64,
    /// `$defaultNavigationMode` (sliding).
    pub default_navigation_mode: NavigationMode,
    /// `$defaultNavigationSize` (5).
    pub default_navigation_size: i64,
}

impl PaginationBuilderArgs {
    /// `new PaginationBuilder($source, $adapters)` with the defaults.
    pub fn new(source: Value, adapters: Vec<SharedAdapter>) -> Self {
        Self {
            source,
            adapters,
            request_stack: None,
            url_generator: None,
            info_formatter: None,
            default_per_page: 20,
            default_page_param: "page".to_owned(),
            adapter: None,
            default_cursor_param: "cursor".to_owned(),
            default_max_offset: 100_000,
            default_navigation_mode: NavigationMode::Sliding,
            default_navigation_size: 5,
        }
    }
}

/// `PaginationBuilder`.
#[derive(Debug, Clone)]
#[must_use]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $lookahead and $throwOnOutOfRange flags"
)]
pub struct PaginationBuilder {
    source: Value,
    adapters: Vec<SharedAdapter>,
    request_stack: Option<RequestStack>,
    info_formatter: Option<PaginationInfoFormatter>,
    adapter: Option<SharedAdapter>,
    per_page: i64,
    mode: NavigationMode,
    mode_parameter: i64,
    pagination_url_generator: PaginationUrlGenerator,
    lookahead: bool,
    total: Option<Total>,
    throw_on_out_of_range: bool,
    max_offset: i64,
}

/// The message of a page parameter that is not a positive integer.
fn bad_page(query_param: &str, previous: Option<Error>) -> Error {
    Error::BadRequestHttp {
        message: format!("The pagination parameter \"{query_param}\" must be a positive integer."),
        previous: previous.map(Box::new),
    }
}

impl PaginationBuilder {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\PaginationBuilder";

    /// `new PaginationBuilder(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a default size of `PHP_INT_MAX`.
    pub fn new(args: PaginationBuilderArgs) -> Result<Self> {
        if args.default_per_page == i64::MAX {
            return Err(Error::invalid_argument(
                "perPage must be less than PHP_INT_MAX.",
            ));
        }
        let pagination_url_generator = PaginationUrlGenerator::new(UrlGeneratorArgs {
            query_param: Some(args.default_page_param),
            request_stack: args.request_stack.clone(),
            url_generator: args.url_generator,
            cursor_param: Some(args.default_cursor_param),
            ..UrlGeneratorArgs::default()
        });
        Ok(Self {
            source: args.source,
            adapters: args.adapters,
            request_stack: args.request_stack,
            info_formatter: args.info_formatter,
            adapter: args.adapter,
            per_page: args.default_per_page,
            mode: args.default_navigation_mode,
            mode_parameter: args.default_navigation_size,
            pagination_url_generator,
            lookahead: false,
            total: None,
            throw_on_out_of_range: false,
            max_offset: args.default_max_offset,
        })
    }

    /// A copy with the navigation `mode` of `size`.
    fn with_mode(&self, mode: NavigationMode, size: i64, name: &str) -> Result<Self> {
        if size < 1 {
            return Err(Error::invalid_argument(format!("{name} must be >= 1.")));
        }
        let mut clone = self.clone();
        clone.mode = mode;
        clone.mode_parameter = size;
        Ok(clone)
    }

    /// A copy with another URL generator.
    fn with_generator(&self, generator: PaginationUrlGenerator) -> Self {
        let mut clone = self.clone();
        clone.pagination_url_generator = generator;
        clone
    }

    /// `sliding($size = 5)`.
    pub fn sliding(&self, size: i64) -> Result<Self> {
        self.with_mode(NavigationMode::Sliding, size, "size")
    }

    /// `fixed($size = 10)`.
    pub fn fixed(&self, size: i64) -> Result<Self> {
        self.with_mode(NavigationMode::Fixed, size, "size")
    }

    /// `full($maxPages = 500)`.
    pub fn full(&self, max_pages: i64) -> Result<Self> {
        self.with_mode(NavigationMode::Full, max_pages, "maxPages")
    }

    /// `perPage($items)`.
    pub fn per_page(&self, items: i64) -> Result<Self> {
        if items < 1 {
            return Err(Error::invalid_argument("perPage must be >= 1."));
        }
        if items == i64::MAX {
            return Err(Error::invalid_argument(
                "perPage must be less than PHP_INT_MAX.",
            ));
        }
        let mut clone = self.clone();
        clone.per_page = items;
        Ok(clone)
    }

    /// `maxOffset($max)`.
    pub fn max_offset(&self, max: i64) -> Result<Self> {
        if max < 0 {
            return Err(Error::invalid_argument("maxOffset must be >= 0."));
        }
        let mut clone = self.clone();
        clone.max_offset = max;
        Ok(clone)
    }

    /// `pageParameter($name)`.
    pub fn page_parameter(&self, name: &str) -> Result<Self> {
        Ok(self.with_generator(self.pagination_url_generator.with_query_parameter(name)?))
    }

    /// `getPageParameterName()`.
    pub fn get_page_parameter_name(&self) -> &str {
        self.pagination_url_generator.get_query_parameter_name()
    }

    /// `hasRoute()`.
    pub fn has_route(&self) -> bool {
        self.pagination_url_generator.get_route_name().is_some()
    }

    /// `route($route, $params)`.
    pub fn route(&self, route: &str, params: PhpArray) -> Result<Self> {
        Ok(self.with_generator(self.pagination_url_generator.with_route(route, params)?))
    }

    /// `queryParameters($params)`.
    pub fn query_parameters(&self, params: &PhpArray) -> Self {
        self.with_generator(self.pagination_url_generator.with_query_parameters(params))
    }

    /// `preserveQueryString()`.
    pub fn preserve_query_string(&self) -> Self {
        self.with_generator(self.pagination_url_generator.with_query_string())
    }

    /// `discardQueryString()`.
    pub fn discard_query_string(&self) -> Self {
        self.with_generator(self.pagination_url_generator.without_query_string())
    }

    /// `excludeQueryParameters(...$names)`.
    pub fn exclude_query_parameters(&self, names: &[&str]) -> Result<Self> {
        Ok(self.with_generator(
            self.pagination_url_generator
                .without_query_parameters(names)?,
        ))
    }

    /// `fragment($fragment)`.
    pub fn fragment(&self, fragment: &str) -> Self {
        self.with_generator(self.pagination_url_generator.with_fragment(fragment))
    }

    /// `path($path)`.
    pub fn path(&self, path: &str) -> Self {
        self.with_generator(self.pagination_url_generator.with_path(path))
    }

    /// `lookahead()`.
    pub fn lookahead(&self) -> Self {
        let mut clone = self.clone();
        clone.lookahead = true;
        clone
    }

    /// `total($total)`: a count or a callable.
    pub fn total(&self, total: Total) -> Result<Self> {
        if let Total::Count(count) = total
            && count < 0
        {
            return Err(Error::invalid_argument(
                "Total must be greater than or equal to 0.",
            ));
        }
        let mut clone = self.clone();
        clone.total = Some(total);
        Ok(clone)
    }

    /// `throwOnOutOfRange()`.
    pub fn throw_on_out_of_range(&self) -> Self {
        let mut clone = self.clone();
        clone.throw_on_out_of_range = true;
        clone
    }

    /// `paginate($page)`: the page of the request when `page` is `None`.
    pub fn paginate(&self, page: Option<i64>) -> Result<Pagination> {
        if self.lookahead && self.total.is_some() {
            return Err(Error::invalid_argument(
                "lookahead() cannot be combined with total(): choose lookahead navigation without an exact total, or numbered pagination with a total.",
            ));
        }
        if self.lookahead && self.throw_on_out_of_range {
            return Err(Error::invalid_argument(
                "lookahead() cannot be combined with throwOnOutOfRange(): detecting an out-of-range page requires an exact total.",
            ));
        }

        let page = match page {
            Some(page) => page,
            None => self.resolve_page_from_request()?,
        };
        if page < 1 {
            return Err(Error::invalid_argument("Page must be >= 1."));
        }

        let adapter = self.resolve_adapter()?;
        let pagination = Pagination::new(PaginationArgs {
            navigation_mode: self.mode,
            navigation_mode_parameter: self.mode_parameter,
            lookahead: self.lookahead,
            total: self.total.clone(),
            info_formatter: self.info_formatter.clone(),
            max_offset: self.max_offset,
            ..PaginationArgs::new(
                self.source.clone(),
                adapter,
                page,
                self.per_page,
                self.pagination_url_generator.clone(),
            )
        })?;

        if self.throw_on_out_of_range {
            pagination.throw_on_out_of_range()?;
        }
        Ok(pagination)
    }

    /// `resolvePageFromRequest()`: the route attribute, else the query
    /// parameter, else 1.
    fn resolve_page_from_request(&self) -> Result<i64> {
        let Some(request) = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request)
        else {
            return Ok(1);
        };
        let query_param = self.get_page_parameter_name();
        let page = request.with(|request| {
            if request.attributes().has(query_param) {
                Some(request.attributes().get_int(query_param, 0).map_err(|e| {
                    (
                        e.class().name().to_owned(),
                        e.message().to_string_lossy().into_owned(),
                    )
                }))
            } else if request.query().has(query_param) {
                Some(request.query().get_int(query_param, 0).map_err(|e| {
                    (
                        e.class().name().to_owned(),
                        e.message().to_string_lossy().into_owned(),
                    )
                }))
            } else {
                None
            }
        });
        let page = match page {
            None => return Ok(1),
            Some(Ok(page)) => page,
            Some(Err((class, message))) => {
                return Err(bad_page(
                    query_param,
                    Some(Error::Thrown { class, message }),
                ));
            }
        };
        if page < 1 {
            return Err(bad_page(query_param, None));
        }
        Ok(page)
    }

    /// `resolveAdapter()`: the explicit adapter, or the first adapter with
    /// the capability of the mode that supports the source.
    fn resolve_adapter(&self) -> Result<SharedAdapter> {
        let (mode, capability) = if self.lookahead {
            ("lookahead", LOOKAHEAD_ADAPTER_INTERFACE)
        } else {
            ("offset", OFFSET_ADAPTER_INTERFACE)
        };
        let capable = |adapter: &SharedAdapter| {
            if self.lookahead {
                adapter.as_lookahead().is_some()
            } else {
                adapter.as_offset().is_some()
            }
        };

        if let Some(adapter) = &self.adapter {
            if !capable(adapter) {
                return Err(Error::invalid_argument(format!(
                    "The adapter \"{}\" does not support \"{mode}\" pagination. Implement \"{capability}\".",
                    adapter.class()
                )));
            }
            return Ok(adapter.clone());
        }

        self.adapters
            .iter()
            .find(|adapter| capable(adapter) && adapter.supports(&self.source))
            .cloned()
            .ok_or_else(|| {
                Error::invalid_argument(format!(
                    "No \"{mode}\" pagination adapter found for source of type \"{}\". Register an adapter implementing \"{capability}\".",
                    self.source.debug_type()
                ))
            })
    }
}
