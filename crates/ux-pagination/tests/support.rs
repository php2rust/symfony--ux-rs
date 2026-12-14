//! Helpers the tests share: a mock `UrlGeneratorInterface` (PHPUnit's
//! `createMock()` with `->with()`, `->willReturn()` and
//! `->willReturnCallback()`), request stacks, and `assertSame()` on PHP
//! values.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the URL generator is a shared service (Arc), as PHP shares objects"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::compare::loose_equals;
use php_value::{Handle, PhpArray, PhpString, Value};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_routing::exception::Error as RoutingError;
use symfony_routing::request_context::RequestContext;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_ux_pagination::navigation::pagination_url_generator::SharedUrlGenerator;

/// What the mock's `generate()` does with its arguments.
type Generate =
    Box<dyn Fn(&str, &PhpArray, ReferenceType) -> Result<PhpString, RoutingError> + Send + Sync>;

/// `->with($route, $params, $referenceType)`.
type Expected = (String, PhpArray, Option<ReferenceType>);

/// A mock `UrlGeneratorInterface` that counts its `generate()` calls and
/// checks their arguments.
pub struct MockUrlGenerator {
    generate: Generate,
    expected: Option<Expected>,
    calls: AtomicUsize,
    context: RequestContext,
    failures: Mutex<Vec<String>>,
}

impl MockUrlGenerator {
    fn build(generate: Generate, expected: Option<Expected>) -> Arc<Self> {
        Arc::new(Self {
            generate,
            expected,
            calls: AtomicUsize::new(0),
            context: RequestContext::default(),
            failures: Mutex::new(Vec::new()),
        })
    }

    /// `->willReturnCallback($callback)`.
    pub fn with_callback(
        callback: impl Fn(&str, &PhpArray, ReferenceType) -> Result<PhpString, RoutingError>
        + Send
        + Sync
        + 'static,
    ) -> Arc<Self> {
        Self::build(Box::new(callback), None)
    }

    /// `createStub(UrlGeneratorInterface::class)`: `generate()` returns `''`.
    pub fn stub() -> Arc<Self> {
        Self::with_callback(|_, _, _| Ok(PhpString::from("")))
    }

    /// `->with($route, $params)->willReturn($url)`: the parameters are
    /// compared with `==` (PHPUnit's equality, any key order).
    pub fn expecting(route: &str, params: PhpArray, url: &str) -> Arc<Self> {
        Self::expecting_reference(route, params, None, url)
    }

    /// `->with($route, $params, $referenceType)->willReturn($url)`.
    pub fn expecting_reference(
        route: &str,
        params: PhpArray,
        reference_type: Option<ReferenceType>,
        url: &str,
    ) -> Arc<Self> {
        let url = url.to_owned();
        Self::build(
            Box::new(move |_, _, _| Ok(PhpString::from(url.as_str()))),
            Some((route.to_owned(), params, reference_type)),
        )
    }

    /// The number of `generate()` calls.
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// `->expects(self::exactly($count))`, and the `->with()` checks.
    ///
    /// # Panics
    ///
    /// When the calls differ.
    pub fn assert_called(&self, count: usize) {
        assert_eq!(count, self.calls(), "generate() calls");
        let failures = self.failures.lock().unwrap();
        assert!(failures.is_empty(), "{failures:?}");
    }

    /// The mock as the generator's `$urlGenerator`.
    pub fn shared(self: &Arc<Self>) -> SharedUrlGenerator {
        Arc::clone(self) as SharedUrlGenerator
    }
}

impl UrlGeneratorInterface for MockUrlGenerator {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let route = String::from_utf8_lossy(name);
        if let Some((expected_route, expected_params, expected_reference)) = &self.expected {
            let mut failures = self.failures.lock().unwrap();
            if route != expected_route.as_str() {
                failures.push(format!("route {route} instead of {expected_route}"));
            }
            if !loose_equals(
                &Value::Array(parameters.clone()),
                &Value::Array(expected_params.clone()),
            ) || parameters.len() != expected_params.len()
            {
                failures.push(format!("params {parameters:?} instead of {expected_params:?}"));
            }
            if expected_reference.is_some_and(|expected| expected != reference_type) {
                failures.push(format!("reference type {reference_type:?}"));
            }
        }
        (self.generate)(&route, &parameters, reference_type)
    }

    fn set_context(&mut self, context: RequestContext) {
        self.context = context;
    }

    fn context(&self) -> &RequestContext {
        &self.context
    }
}

/// `new Request($query)`.
pub fn request(query: PhpArray) -> Request {
    Request::new(Parameters {
        query,
        ..Parameters::default()
    })
    .unwrap()
}

/// `Request::create($uri)`.
pub fn create(uri: &str) -> Request {
    Request::create(uri).unwrap()
}

/// `$request->attributes->set('_route', $route)` and `_route_params`.
pub fn with_route(mut request: Request, route: &str, params: PhpArray) -> Request {
    request
        .attributes_mut()
        .set("_route", Value::from(route));
    request
        .attributes_mut()
        .set("_route_params", Value::Array(params));
    request
}

/// `new RequestStack()` with `$request` pushed.
pub fn stack(request: Request) -> RequestStack {
    let stack = RequestStack::new([]);
    stack.push(Handle::new(request));
    stack
}

/// `assertSame($expected, $actual)` on arrays.
pub fn assert_same(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(actual.clone())),
        "expected {expected:#?}\nactual {actual:#?}"
    );
}
