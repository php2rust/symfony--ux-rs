//! Port of `Symfony\UX\Pagination\Navigation\PaginationUrlGenerator`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Navigation/PaginationUrlGenerator.php

#![expect(
    clippy::disallowed_types,
    reason = "the URL generator is a shared service (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::url::http_build_query;
use php_value::{Key, PhpArray, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_routing::exception::Class as RoutingClass;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};

use crate::exception::{Error, Result};
use crate::navigation::query_string_policy::QueryStringPolicy;
use crate::php::{array_diff_key, array_merge, set, unset};

/// A URL generator (`UrlGeneratorInterface`), shared.
pub type SharedUrlGenerator = Arc<dyn UrlGeneratorInterface + Send + Sync>;

/// `final class PaginationUrlGenerator`: builds the URLs of pages and
/// cursors from a route, the current request's route, or a path.
#[derive(Clone)]
pub struct PaginationUrlGenerator {
    query_param: String,
    route: Option<String>,
    route_params: PhpArray,
    appends: PhpArray,
    fragment: Option<String>,
    query_string_policy: QueryStringPolicy,
    excluded_query_parameters: Vec<String>,
    base_path: Option<String>,
    request_stack: Option<RequestStack>,
    url_generator: Option<SharedUrlGenerator>,
    cursor_param: String,
}

impl fmt::Debug for PaginationUrlGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaginationUrlGenerator")
            .field("query_param", &self.query_param)
            .field("route", &self.route)
            .field("route_params", &self.route_params)
            .field("appends", &self.appends)
            .field("fragment", &self.fragment)
            .field("query_string_policy", &self.query_string_policy)
            .field("excluded_query_parameters", &self.excluded_query_parameters)
            .field("base_path", &self.base_path)
            .field("cursor_param", &self.cursor_param)
            .finish_non_exhaustive()
    }
}

impl Default for PaginationUrlGenerator {
    /// `new PaginationUrlGenerator()`.
    fn default() -> Self {
        Self {
            query_param: "page".to_owned(),
            route: None,
            route_params: PhpArray::new(),
            appends: PhpArray::new(),
            fragment: None,
            query_string_policy: QueryStringPolicy::Preserve,
            excluded_query_parameters: Vec::new(),
            base_path: None,
            request_stack: None,
            url_generator: None,
            cursor_param: "cursor".to_owned(),
        }
    }
}

/// The constructor's arguments, by name (`new PaginationUrlGenerator(...)`).
#[derive(Clone, Default)]
pub struct UrlGeneratorArgs {
    /// `$queryParam` (`'page'` when `None`).
    pub query_param: Option<String>,
    /// `$route`.
    pub route: Option<String>,
    /// `$routeParams`.
    pub route_params: PhpArray,
    /// `$appends`.
    pub appends: PhpArray,
    /// `$fragment`.
    pub fragment: Option<String>,
    /// `$queryStringPolicy`.
    pub query_string_policy: QueryStringPolicy,
    /// `$excludedQueryParameters`.
    pub excluded_query_parameters: Vec<String>,
    /// `$basePath`.
    pub base_path: Option<String>,
    /// `$requestStack`.
    pub request_stack: Option<RequestStack>,
    /// `$urlGenerator`.
    pub url_generator: Option<SharedUrlGenerator>,
    /// `$cursorParam` (`'cursor'` when `None`).
    pub cursor_param: Option<String>,
}

impl PaginationUrlGenerator {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Navigation\\PaginationUrlGenerator";

    /// `new PaginationUrlGenerator(...$args)`.
    #[must_use]
    pub fn new(args: UrlGeneratorArgs) -> Self {
        Self {
            query_param: args.query_param.unwrap_or_else(|| "page".to_owned()),
            route: args.route,
            route_params: args.route_params,
            appends: args.appends,
            fragment: args.fragment,
            query_string_policy: args.query_string_policy,
            excluded_query_parameters: args.excluded_query_parameters,
            base_path: args.base_path,
            request_stack: args.request_stack,
            url_generator: args.url_generator,
            cursor_param: args.cursor_param.unwrap_or_else(|| "cursor".to_owned()),
        }
    }

    /// `new PaginationUrlGenerator(basePath: $path)`.
    #[must_use]
    pub fn with_base_path(path: impl Into<String>) -> Self {
        Self {
            base_path: Some(path.into()),
            ..Self::default()
        }
    }

    /// `getQueryParameterName()`.
    #[must_use]
    pub fn get_query_parameter_name(&self) -> &str {
        &self.query_param
    }

    /// `getRouteName()`.
    #[must_use]
    pub fn get_route_name(&self) -> Option<&str> {
        self.route.as_deref()
    }

    /// `getCursorParameterName()`.
    #[must_use]
    pub fn get_cursor_parameter_name(&self) -> &str {
        &self.cursor_param
    }

    /// The request stack, if any.
    #[must_use]
    pub const fn request_stack(&self) -> Option<&RequestStack> {
        self.request_stack.as_ref()
    }

    /// The URL generator, if any.
    #[must_use]
    pub const fn url_generator(&self) -> Option<&SharedUrlGenerator> {
        self.url_generator.as_ref()
    }

    /// `withQueryParameter($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name.
    pub fn with_query_parameter(&self, name: &str) -> Result<Self> {
        if name.is_empty() {
            return Err(Error::invalid_argument(
                "Query parameter name must not be empty.",
            ));
        }
        Ok(Self {
            query_param: name.to_owned(),
            ..self.clone()
        })
    }

    /// `withCursorParameter($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name.
    pub fn with_cursor_parameter(&self, name: &str) -> Result<Self> {
        if name.is_empty() {
            return Err(Error::invalid_argument(
                "Cursor parameter name must not be empty.",
            ));
        }
        Ok(Self {
            cursor_param: name.to_owned(),
            ..self.clone()
        })
    }

    /// `withRoute($route, $parameters)`: drops the base path.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty route name.
    pub fn with_route(&self, route: &str, parameters: PhpArray) -> Result<Self> {
        if route.is_empty() {
            return Err(Error::invalid_argument("Route name must not be empty."));
        }
        Ok(Self {
            route: Some(route.to_owned()),
            route_params: parameters,
            base_path: None,
            ..self.clone()
        })
    }

    /// `withQueryParameters($parameters)`: added to the ones already set
    /// (`array_merge()`).
    #[must_use]
    pub fn with_query_parameters(&self, parameters: &PhpArray) -> Self {
        Self {
            appends: array_merge(&self.appends, parameters),
            ..self.clone()
        }
    }

    /// `withQueryString()`.
    #[must_use]
    pub fn with_query_string(&self) -> Self {
        Self {
            query_string_policy: QueryStringPolicy::Preserve,
            ..self.clone()
        }
    }

    /// `withoutQueryString()`.
    #[must_use]
    pub fn without_query_string(&self) -> Self {
        Self {
            query_string_policy: QueryStringPolicy::Discard,
            ..self.clone()
        }
    }

    /// `withoutQueryParameters(...$names)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name.
    pub fn without_query_parameters(&self, names: &[&str]) -> Result<Self> {
        if names.iter().any(|name| name.is_empty()) {
            return Err(Error::invalid_argument(
                "Query parameter names must not be empty.",
            ));
        }
        // array_values(array_unique([...$this->excludedQueryParameters, ...$names]))
        let mut excluded: Vec<String> = Vec::new();
        for name in self
            .excluded_query_parameters
            .iter()
            .map(String::as_str)
            .chain(names.iter().copied())
        {
            if !excluded.iter().any(|seen| seen == name) {
                excluded.push(name.to_owned());
            }
        }
        Ok(Self {
            excluded_query_parameters: excluded,
            ..self.clone()
        })
    }

    /// `withFragment($fragment)`.
    #[must_use]
    pub fn with_fragment(&self, fragment: &str) -> Self {
        Self {
            fragment: Some(fragment.to_owned()),
            ..self.clone()
        }
    }

    /// `withPath($path)`: drops the route.
    #[must_use]
    pub fn with_path(&self, path: &str) -> Self {
        Self {
            route: None,
            route_params: PhpArray::new(),
            base_path: Some(path.to_owned()),
            ..self.clone()
        }
    }

    /// `withRequestStack()` of the builders: the same generator on
    /// another request stack.
    #[must_use]
    pub fn with_request_stack(&self, request_stack: Option<RequestStack>) -> Self {
        Self {
            request_stack,
            ..self.clone()
        }
    }

    /// The same generator with another URL generator.
    #[must_use]
    pub fn with_url_generator(&self, url_generator: Option<SharedUrlGenerator>) -> Self {
        Self {
            url_generator,
            ..self.clone()
        }
    }

    /// `getUrl($page)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a page below 1, and the router's
    /// exceptions.
    pub fn get_url(&self, page: i64) -> Result<String> {
        if page < 1 {
            return Err(Error::invalid_argument(
                "Page must be greater than or equal to 1.",
            ));
        }
        self.generate_url(self.build_page_params(page), false)
    }

    /// `getAbsoluteUrl($page)`.
    ///
    /// # Errors
    ///
    /// As [`Self::get_url`]; `RuntimeException` without a request nor a
    /// route.
    pub fn get_absolute_url(&self, page: i64) -> Result<String> {
        if page < 1 {
            return Err(Error::invalid_argument(
                "Page must be greater than or equal to 1.",
            ));
        }
        self.generate_url(self.build_page_params(page), true)
    }

    /// `getCursorUrl($cursorValue)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty cursor, and the router's
    /// exceptions.
    pub fn get_cursor_url(&self, cursor_value: &str) -> Result<String> {
        if cursor_value.is_empty() {
            return Err(Error::invalid_argument("Cursor value must not be empty."));
        }
        self.generate_url(self.build_cursor_params(cursor_value), false)
    }

    // -------------------------------------------------------------------
    // Param builders
    // -------------------------------------------------------------------

    fn build_page_params(&self, page: i64) -> PhpArray {
        let mut params = self.build_base_params();
        unset(&mut params, &self.cursor_param);

        // Add page param (omit for page 1)
        if page == 1 {
            unset(&mut params, &self.query_param);
        } else {
            set(&mut params, &self.query_param, page);
        }
        params
    }

    fn build_cursor_params(&self, cursor_value: &str) -> PhpArray {
        let mut params = self.build_base_params();
        unset(&mut params, &self.query_param);
        set(&mut params, &self.cursor_param, cursor_value);
        params
    }

    fn build_base_params(&self) -> PhpArray {
        let mut params = self.route_params.clone();

        for name in &self.excluded_query_parameters {
            unset(&mut params, name);
        }

        array_merge(&params, &self.appends)
    }

    /// `buildPreservedQueryParams($params)`: the query parameters of the
    /// current request to preserve, except those that `params` sets.
    fn build_preserved_query_params(&self, params: &PhpArray) -> PhpArray {
        if self.query_string_policy != QueryStringPolicy::Preserve {
            return PhpArray::new();
        }

        // Route parameters are canonical: a preserved query parameter must
        // never override a path parameter of the current route.
        let mut query = array_diff_key(
            &array_diff_key(
                &self.get_current_query_params(),
                &self.get_current_route_params(),
            ),
            params,
        );
        unset(&mut query, &self.cursor_param);

        for name in &self.excluded_query_parameters {
            unset(&mut query, name);
        }

        query
    }

    // -------------------------------------------------------------------
    // URL generation (single path for explicit route, auto-detect, and fallback)
    // -------------------------------------------------------------------

    fn generate_url(&self, params: PhpArray, absolute: bool) -> Result<String> {
        let reference_type = if absolute {
            ReferenceType::AbsoluteUrl
        } else {
            ReferenceType::AbsolutePath
        };
        let query = self.build_preserved_query_params(&params);

        // 1. Explicit route: developer called ->withRoute('blog_list')
        if let (Some(route), Some(url_generator)) = (&self.route, &self.url_generator) {
            return Ok(self.append_fragment(self.generate_route(
                url_generator.as_ref(),
                route,
                params,
                query,
                reference_type,
            )?));
        }

        // 2. Auto-detect route from current request.
        //    Merges params into the current route params so the UrlGenerator
        //    places {page} in the path when the route defines it.
        if self.base_path.is_none()
            && let Some(url) = self.generate_from_current_route(&params, &query, reference_type)?
        {
            return Ok(self.append_fragment(url));
        }

        // 3. Fallback: basePath (or raw pathInfo) + query string
        let request = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request);
        let mut path = match (&self.base_path, &request) {
            (Some(base_path), _) => base_path.clone(),
            (None, Some(request)) => request
                .with_mut(Request::get_path_info)
                .map_err(|e| Error::Thrown {
                    class: e.class().name().to_owned(),
                    message: e.message().to_string_lossy().into_owned(),
                })?
                .to_string_lossy()
                .into_owned(),
            (None, None) => String::new(),
        };

        if absolute {
            let Some(request) = &request else {
                return Err(Error::runtime(
                    "Cannot generate an absolute pagination URL without a Request or a Router route.",
                ));
            };
            let host = request
                .with_mut(Request::get_scheme_and_http_host)
                .map_err(|e| Error::Thrown {
                    class: e.class().name().to_owned(),
                    message: e.message().to_string_lossy().into_owned(),
                })?;
            path = format!("{}{path}", host.to_string_lossy());
        }

        let query = http_build_query(&array_merge(&query, &params), b"&").unwrap_or_default();
        let url = if query.is_empty() {
            path
        } else {
            format!("{path}?{}", String::from_utf8_lossy(&query))
        };

        Ok(self.append_fragment(url))
    }

    fn generate_from_current_route(
        &self,
        params: &PhpArray,
        query: &PhpArray,
        reference_type: ReferenceType,
    ) -> Result<Option<String>> {
        let Some(url_generator) = &self.url_generator else {
            return Ok(None);
        };
        let Some(request) = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request)
        else {
            return Ok(None);
        };

        let route_name = request.with(|request| request.attributes().get("_route", Value::Null));
        let Value::String(route_name) = route_name else {
            return Ok(None);
        };

        let mut route_params = self.get_current_route_params();
        // Remove the pagination param from current route params so $params controls it
        unset(&mut route_params, &self.query_param);

        self.generate_route(
            url_generator.as_ref(),
            &route_name.to_string_lossy(),
            array_merge(&route_params, params),
            query.clone(),
            reference_type,
        )
        .map(Some)
    }

    fn generate_route(
        &self,
        url_generator: &(dyn UrlGeneratorInterface + Send + Sync),
        route: &str,
        mut params: PhpArray,
        mut query: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<String> {
        // The query string of the request must not fill a placeholder of the route, nor set its fragment
        unset(&mut query, "_fragment");

        if !query.is_empty() {
            if let Some(Value::Array(own)) = params.get(&Key::from("_query")) {
                query = array_merge(&query, own);
            }
            set(&mut params, "_query", query);
        }

        let has_page = params.contains_key(&Key::from(self.query_param.as_str()));
        match url_generator.generate(route.as_bytes(), params.clone(), reference_type) {
            Ok(url) => Ok(url.to_string_lossy().into_owned()),
            Err(error)
                if error.class() == RoutingClass::MissingMandatoryParameters && !has_page =>
            {
                set(&mut params, &self.query_param, 1);
                url_generator
                    .generate(route.as_bytes(), params, reference_type)
                    .map(|url| url.to_string_lossy().into_owned())
                    .map_err(Error::from)
            }
            Err(error) => Err(error.into()),
        }
    }

    // -------------------------------------------------------------------
    // Helpers
    // -------------------------------------------------------------------

    fn get_current_route_params(&self) -> PhpArray {
        let params = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request)
            .map(|request| {
                request.with(|request| request.attributes().get("_route_params", Value::Null))
            });
        match params {
            Some(Value::Array(params)) => params,
            _ => PhpArray::new(),
        }
    }

    fn get_current_query_params(&self) -> PhpArray {
        let Some(request) = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request)
        else {
            return PhpArray::new();
        };
        let mut params = request.with(|request| request.query().all().clone());
        unset(&mut params, &self.query_param);
        params
    }

    fn append_fragment(&self, url: String) -> String {
        match &self.fragment {
            None => url,
            Some(fragment) => format!("{url}#{fragment}"),
        }
    }
}
