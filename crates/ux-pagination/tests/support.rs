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

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::compare::loose_equals;
use php_value::{Handle, PhpArray, PhpString, Value, date_create};
use symfony_http_foundation::request::{Create, Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_routing::exception::Error as RoutingError;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::{ReferenceType, UrlGenerator, UrlGeneratorInterface};
use symfony_ux_pagination::navigation::pagination_url_generator::SharedUrlGenerator;
use twig::runtime::{Call, R};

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
        let failures = self.failures.lock().unwrap().clone();
        assert_eq!(Vec::<String>::new(), failures);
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
            let mut failures = Vec::new();
            if route != expected_route.as_str() {
                failures.push(format!("route {route} instead of {expected_route}"));
            }
            if !loose_equals(
                &Value::Array(parameters.clone()),
                &Value::Array(expected_params.clone()),
            ) || parameters.len() != expected_params.len()
            {
                failures.push(format!(
                    "params {parameters:?} instead of {expected_params:?}"
                ));
            }
            if expected_reference.is_some_and(|expected| expected != reference_type) {
                failures.push(format!("reference type {reference_type:?}"));
            }
            self.failures.lock().unwrap().extend(failures);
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
    request.attributes_mut().set("_route", Value::from(route));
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

/// `range($from, $to)` as a PHP list.
pub fn range(from: i64, to: i64) -> Value {
    Value::Array(PhpArray::list((from..=to).map(Value::Int)))
}

/// A PHP list of `values`.
pub fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// A PHP list of ints.
pub fn ints(values: &[i64]) -> Vec<Value> {
    values.iter().copied().map(Value::Int).collect()
}

/// A PHP array with string keys.
pub fn assoc(entries: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    Value::Array(array)
}

/// `$item[$key]` of an array item.
pub fn field(item: &Value, key: &str) -> Value {
    match item {
        Value::Array(array) => array
            .get(&php_value::Key::from(key))
            .cloned()
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `['id' => $i, 'name' => 'Item '.$i]` for `$i` in 1..=count.
pub fn items_source(count: i64) -> Value {
    list((1..=count).map(|i| {
        assoc(&[
            ("id", Value::Int(i)),
            ("name", Value::from(format!("Item {i}").as_str())),
        ])
    }))
}

/// `new \DateTimeImmutable($text)`.
pub fn date(text: &str) -> Value {
    date_create::date_create(text.as_bytes(), None)
        .unwrap()
        .unwrap()
        .object()
}

/// An object of an anonymous class: getters that return values, and
/// public properties.
#[derive(Debug, Default)]
pub struct TestObject {
    /// `public function <name>()` returning the value.
    pub methods: Vec<(String, Value)>,
    /// The public properties.
    pub properties: PhpArray,
}

impl TestObject {
    /// An object with `method()` returning `value`.
    pub fn with_method(mut self, method: &str, value: Value) -> Self {
        self.methods.push((method.to_owned(), value));
        self
    }

    /// An object with a public property.
    pub fn with_property(mut self, name: &str, value: Value) -> Self {
        self.properties.insert(name, value);
        self
    }

    /// The object as a PHP value.
    pub fn value(self) -> Value {
        Value::new_object(self)
    }
}

impl php_value::PhpObject for TestObject {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        self.properties.clone()
    }

    fn methods(&self) -> Vec<String> {
        self.methods.iter().map(|(name, _)| name.clone()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php_value::Thrown>> {
        self.methods
            .iter()
            .find(|(method, _)| method.eq_ignore_ascii_case(name))
            .map(|(_, value)| Ok(value.clone()))
    }
}

/// `new \stdClass()`.
pub fn std_class() -> Value {
    #[derive(Debug)]
    struct StdClass;
    impl php_value::PhpObject for StdClass {
        fn class(&self) -> &'static str {
            "stdClass"
        }
        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }
    }
    Value::new_object(StdClass)
}

/// `expectException($class)` and `expectExceptionMessage($message)`:
/// the error is an instance of `class` and its message contains
/// `message`.
pub fn assert_error<T: fmt::Debug>(
    result: symfony_ux_pagination::Result<T>,
    class: &str,
    message: &str,
) {
    let error = result.expect_err("an exception");
    assert!(
        error.is_instance_of(class),
        "{} is not a {class}",
        error.class()
    );
    assert!(
        error.message().contains(message),
        "\"{}\" does not contain \"{message}\"",
        error.message()
    );
}

/// A mock `TranslatorInterface`: `trans()` checks its arguments (when
/// expected) and returns a fixed message.
pub struct MockTranslator {
    expected: Option<(String, PhpArray)>,
    message: String,
    calls: AtomicUsize,
    failures: Mutex<Vec<String>>,
}

impl MockTranslator {
    /// `->with($id, $parameters, 'UXPaginationBundle')->willReturn($message)`.
    pub fn expecting(id: &str, parameters: &[(&str, i64)], message: &str) -> Arc<Self> {
        let mut array = PhpArray::new();
        for (name, value) in parameters {
            array.insert(*name, Value::Int(*value));
        }
        Arc::new(Self {
            expected: Some((id.to_owned(), array)),
            message: message.to_owned(),
            calls: AtomicUsize::new(0),
            failures: Mutex::new(Vec::new()),
        })
    }

    /// `createStub()` with `->willReturn($message)`.
    pub fn stub(message: &str) -> Arc<Self> {
        Arc::new(Self {
            expected: None,
            message: message.to_owned(),
            calls: AtomicUsize::new(0),
            failures: Mutex::new(Vec::new()),
        })
    }

    /// `->expects(self::once())`.
    pub fn assert_called_once(&self) {
        assert_eq!(1, self.calls.load(Ordering::SeqCst));
        assert_eq!(Vec::<String>::new(), *self.failures.lock().unwrap());
    }
}

impl symfony_translation_contracts::TranslatorInterface for MockTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        _locale: Option<&str>,
    ) -> Result<PhpString, php_value::Thrown> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some((expected_id, expected_parameters)) = &self.expected {
            let id = String::from_utf8_lossy(id.unwrap_or_default()).into_owned();
            if &id != expected_id
                || parameters != expected_parameters
                || domain != Some("UXPaginationBundle")
            {
                self.failures
                    .lock()
                    .unwrap()
                    .push(format!("trans({id:?}, {parameters:?}, {domain:?})"));
            }
        }
        Ok(PhpString::from(self.message.as_str()))
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

/// `array_column($items, $key)`.
pub fn column(items: &[Value], key: &str) -> Vec<Value> {
    items.iter().map(|item| field(item, key)).collect()
}

/// `Request::create($uri, 'GET', $parameters)`.
pub fn create_with(uri: &str, parameters: &[(&str, &str)]) -> Request {
    let mut array = PhpArray::new();
    for (key, value) in parameters {
        array.insert(*key, Value::from(*value));
    }
    Request::create_with(
        uri,
        Create {
            parameters: array,
            ..Default::default()
        },
    )
    .unwrap()
}

/// `new UrlGenerator($routes, new RequestContext())` for one route.
pub fn url_generator(name: &str, path: &str) -> SharedUrlGenerator {
    let mut routes = RouteCollection::new();
    routes.add(name, Route::new(path).unwrap(), 0);
    Arc::new(UrlGenerator::new(
        routes,
        RequestContext::default(),
        None,
        None,
    ))
}

/// The `|trans` stub filter of `TemplateIntegrationTest`:
/// `static fn (string $key) => $key`.
#[expect(clippy::unnecessary_wraps, reason = "a Twig filter returns a result")]
pub fn trans_stub(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    Ok(arguments.into_iter().next().unwrap_or(Value::Null))
}
