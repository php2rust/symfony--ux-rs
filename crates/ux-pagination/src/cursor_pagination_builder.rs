//! `CursorPaginationBuilder`: the immutable builder of cursor pagination,
//! from `PaginatorInterface::cursor()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/CursorPaginationBuilder.php

use php_value::{Key, PhpArray, Value};
use symfony_http_foundation::request_stack::RequestStack;

use crate::adapter::{CURSOR_ADAPTER_INTERFACE, SharedAdapter};
use crate::cursor::CursorBoundary;
use crate::cursor_pagination::{CursorPagination, CursorPaginationArgs, SharedCursorCodec};
use crate::navigation::PaginationUrlGenerator;
use crate::navigation::pagination_url_generator::{SharedUrlGenerator, UrlGeneratorArgs};
use crate::pagination_info_formatter::PaginationInfoFormatter;
use crate::{Error, Result};

/// The longest cursor parameter, in bytes.
const MAX_CURSOR_LENGTH: usize = 4096;

/// The arguments of `new CursorPaginationBuilder(...)`.
#[derive(Clone)]
pub struct CursorPaginationBuilderArgs {
    /// `$source`.
    pub source: Value,
    /// `$adapters`.
    pub adapters: Vec<SharedAdapter>,
    /// `$codec`.
    pub codec: SharedCursorCodec,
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
}

impl CursorPaginationBuilderArgs {
    /// `new CursorPaginationBuilder($source, $adapters, $codec)` with the
    /// defaults.
    pub fn new(source: Value, adapters: Vec<SharedAdapter>, codec: SharedCursorCodec) -> Self {
        Self {
            source,
            adapters,
            codec,
            request_stack: None,
            url_generator: None,
            info_formatter: None,
            default_per_page: 20,
            default_page_param: "page".to_owned(),
            default_cursor_param: "cursor".to_owned(),
        }
    }
}

/// Where the cursor comes from.
#[derive(Debug, Clone)]
enum CursorSource {
    /// The request's cursor parameter.
    Request,
    /// `cursor($cursor)` (`$cursorExplicit`).
    Explicit(Option<String>),
}

/// `CursorPaginationBuilder`.
#[derive(Debug, Clone)]
#[must_use]
pub struct CursorPaginationBuilder {
    source: Value,
    adapters: Vec<SharedAdapter>,
    codec: SharedCursorCodec,
    request_stack: Option<RequestStack>,
    info_formatter: Option<PaginationInfoFormatter>,
    fields: Option<Vec<String>>,
    direction: Option<String>,
    per_page: i64,
    /// `$cursor` and `$cursorExplicit`.
    cursor: CursorSource,
    context: Option<String>,
    pagination_url_generator: PaginationUrlGenerator,
}

impl CursorPaginationBuilder {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\CursorPaginationBuilder";

    /// `new CursorPaginationBuilder(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a default size of `PHP_INT_MAX`.
    pub fn new(args: CursorPaginationBuilderArgs) -> Result<Self> {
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
            codec: args.codec,
            request_stack: args.request_stack,
            info_formatter: args.info_formatter,
            fields: None,
            direction: None,
            per_page: args.default_per_page,
            cursor: CursorSource::Request,
            context: None,
            pagination_url_generator,
        })
    }

    /// A copy with another URL generator.
    fn with_generator(&self, generator: PaginationUrlGenerator) -> Self {
        let mut clone = self.clone();
        clone.pagination_url_generator = generator;
        clone
    }

    /// `orderBy($fields, $direction = 'DESC')`.
    pub fn order_by<S: AsRef<str>>(&self, fields: &[S], direction: &str) -> Result<Self> {
        let fields: Vec<String> = fields.iter().map(|f| f.as_ref().to_owned()).collect();
        if fields.is_empty() || fields.iter().any(String::is_empty) {
            return Err(Error::invalid_argument(
                "Cursor order fields must be non-empty strings.",
            ));
        }
        let direction = direction.to_ascii_uppercase();
        if direction != "ASC" && direction != "DESC" {
            return Err(Error::invalid_argument(
                "direction must be \"ASC\" or \"DESC\".",
            ));
        }
        let mut clone = self.clone();
        clone.fields = Some(fields);
        clone.direction = Some(direction);
        Ok(clone)
    }

    /// `perPage($perPage)`.
    pub fn per_page(&self, per_page: i64) -> Result<Self> {
        if per_page < 1 {
            return Err(Error::invalid_argument("perPage must be >= 1."));
        }
        if per_page == i64::MAX {
            return Err(Error::invalid_argument(
                "perPage must be less than PHP_INT_MAX.",
            ));
        }
        let mut clone = self.clone();
        clone.per_page = per_page;
        Ok(clone)
    }

    /// `cursor($cursor)`: an explicit cursor (`None` for the first page);
    /// the request is not read.
    pub fn cursor(&self, cursor: Option<&str>) -> Self {
        let mut clone = self.clone();
        clone.cursor = CursorSource::Explicit(cursor.map(str::to_owned));
        clone
    }

    /// `cursorParameter($name)`.
    pub fn cursor_parameter(&self, name: &str) -> Result<Self> {
        Ok(self.with_generator(self.pagination_url_generator.with_cursor_parameter(name)?))
    }

    /// `context($context)`.
    pub fn context(&self, context: &str) -> Result<Self> {
        if context.is_empty() {
            return Err(Error::invalid_argument("Cursor context must not be empty."));
        }
        let mut clone = self.clone();
        clone.context = Some(context.to_owned());
        Ok(clone)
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

    /// `paginate()`. The cursor is decoded here: an invalid cursor must
    /// fail in a request context, not during template rendering where
    /// Twig wraps the exception and its HTTP status is lost.
    pub fn paginate(&self) -> Result<CursorPagination> {
        let adapter = self.resolve_adapter()?;
        let cursor_adapter = adapter.as_cursor().ok_or_else(|| self.no_adapter())?;
        let cursor = match &self.cursor {
            CursorSource::Explicit(cursor) => cursor.clone(),
            CursorSource::Request => self.resolve_cursor_from_request()?,
        };
        let context = cursor_adapter.get_cursor_context(&self.source, self.context.as_deref())?;
        let order = cursor_adapter.resolve_cursor_order(
            &self.source,
            self.fields.as_deref(),
            self.direction.as_deref(),
        )?;

        let boundary = cursor
            .as_deref()
            .map(|cursor| -> Result<CursorBoundary> {
                let decoded = self
                    .codec
                    .decode(cursor, &order.get_fingerprint(), &context)
                    .map_err(|exception| {
                        if exception.is_instance_of("InvalidArgumentException") {
                            Error::invalid_cursor(exception.message(), Some(exception))
                        } else {
                            exception
                        }
                    })?;
                Ok(CursorBoundary {
                    values: decoded.values,
                    forward: decoded.forward,
                })
            })
            .transpose()?;

        CursorPagination::new(CursorPaginationArgs {
            info_formatter: self.info_formatter.clone(),
            boundary,
            ..CursorPaginationArgs::new(
                self.source.clone(),
                adapter,
                cursor.as_deref(),
                self.per_page,
                order,
                self.codec.clone(),
                &context,
                self.pagination_url_generator.clone(),
            )
        })
    }

    /// `resolveCursorFromRequest()`.
    fn resolve_cursor_from_request(&self) -> Result<Option<String>> {
        let Some(request) = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request)
        else {
            return Ok(None);
        };
        let cursor_param = self.pagination_url_generator.get_cursor_parameter_name();
        let value =
            request.with(|request| request.query().all().get(&Key::from(cursor_param)).cloned());
        match value {
            None => Ok(None),
            Some(Value::String(value))
                if !value.as_bytes().is_empty() && value.as_bytes().len() <= MAX_CURSOR_LENGTH =>
            {
                Ok(Some(value.to_string_lossy().into_owned()))
            }
            Some(_) => Err(Error::invalid_cursor(
                format!(
                    "The \"{cursor_param}\" cursor parameter must be a non-empty string of at most 4096 bytes."
                ),
                None,
            )),
        }
    }

    /// The error when no adapter supports the source.
    fn no_adapter(&self) -> Error {
        Error::invalid_argument(format!(
            "No cursor pagination adapter found for source of type \"{}\". Register an adapter implementing \"{CURSOR_ADAPTER_INTERFACE}\".",
            self.source.debug_type()
        ))
    }

    /// `resolveAdapter()`.
    fn resolve_adapter(&self) -> Result<SharedAdapter> {
        self.adapters
            .iter()
            .find(|adapter| adapter.as_cursor().is_some() && adapter.supports(&self.source))
            .cloned()
            .ok_or_else(|| self.no_adapter())
    }
}
