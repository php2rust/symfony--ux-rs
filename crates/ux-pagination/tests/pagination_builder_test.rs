//! Port of tests/PaginationBuilderTest.php.
//!
//! Upstream: symfony/ux-pagination tests/PaginationBuilderTest.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{PhpArray, PhpString, Value};
use rstest::rstest;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_pagination::adapter::{
    ArrayPaginationAdapter, CursorAdapterInterface, OffsetAdapterInterface,
    PaginationAdapterInterface, SharedAdapter,
};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorOrder, CursorSlice};
use symfony_ux_pagination::{
    Error, NumberedPaginationInterface, PaginationBuilder, PaginationBuilderArgs,
    PaginationInterface, Result, Total,
};

use crate::support::{MockUrlGenerator, ints, list, range, request, stack, std_class};

const INVALID_ARGUMENT: &str = "InvalidArgumentException";

/// `[new ArrayPaginationAdapter()]`.
fn array_adapters() -> Vec<SharedAdapter> {
    vec![Arc::new(ArrayPaginationAdapter::new())]
}

/// `builder($source)`.
fn builder(source: Value) -> PaginationBuilder {
    PaginationBuilder::new(PaginationBuilderArgs::new(source, array_adapters())).unwrap()
}

/// `builderWithRequest($source, $requestStack)`.
fn builder_with_request(source: Value, request_stack: RequestStack) -> PaginationBuilder {
    PaginationBuilder::new(PaginationBuilderArgs {
        request_stack: Some(request_stack),
        ..PaginationBuilderArgs::new(source, array_adapters())
    })
    .unwrap()
}

/// `[]`.
fn empty() -> Value {
    list([])
}

/// A PHP array with string keys and values.
fn strings(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, Value::from(*value));
    }
    array
}

/// `new Request(query: $query)` with the `blog_list` route and the
/// `$name` path parameter set to `$page`.
fn path_page_stack(query: PhpArray, name: &str, page: Value) -> RequestStack {
    let mut request = request(query);
    let mut params = PhpArray::new();
    params.insert(name, page.clone());
    request
        .attributes_mut()
        .set("_route", Value::from("blog_list"));
    request.attributes_mut().set(name, page);
    request
        .attributes_mut()
        .set("_route_params", Value::Array(params));
    stack(request)
}

/// `assertSame(1, 1)`, with the error printed when `result` fails.
fn assert_error<T>(result: Result<T>, class: &str, message: &str) {
    let Err(error) = result else {
        panic!("an exception was expected");
    };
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

#[test]
fn testBasicBuild() {
    let result = builder(range(1, 100)).paginate(Some(1)).unwrap();

    assert_eq!(1, result.get_current_page());
    assert_eq!(20, result.count().unwrap()); // default perPage
}

#[rstest]
#[case::zero_integer(Value::Int(0))]
#[case::negative_string(Value::from("-1"))]
#[case::float_string(Value::from("1.5"))]
#[case::letters(Value::from("foo"))]
#[case::array(list([Value::from("2")]))]
#[case::integer_overflow(Value::from("9".repeat(100).as_str()))]
fn testInvalidRequestPageIsRejected(#[case] value: Value) {
    let mut query = PhpArray::new();
    query.insert("page", value);
    let builder = builder_with_request(range(1, 100), stack(request(query)));

    assert_error(
        builder.paginate(None),
        "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException",
        "pagination parameter \"page\" must be a positive integer",
    );
}

#[test]
fn testRoutePageHasPriorityOverQueryPage() {
    let request_stack = path_page_stack(strings(&[("page", "9")]), "page", Value::from("3"));

    let result = builder_with_request(range(1, 100), request_stack)
        .paginate(None)
        .unwrap();

    assert_eq!(3, result.get_current_page());
}

#[test]
fn testPerPage() {
    let result = builder(range(1, 100))
        .per_page(5)
        .unwrap()
        .paginate(Some(2))
        .unwrap();

    assert_eq!(2, result.get_current_page());
    assert_eq!(5, result.get_items_per_page());
    assert_eq!(ints(&[6, 7, 8, 9, 10]), result.get_items().unwrap());
}

#[test]
fn testPerPageThrowsForInvalid() {
    assert_error(builder(empty()).per_page(0), INVALID_ARGUMENT, "");
}

#[test]
fn testPerPageRejectsIntegerOverflow() {
    assert_error(
        builder(empty()).per_page(i64::MAX),
        INVALID_ARGUMENT,
        "less than PHP_INT_MAX",
    );
}

#[test]
fn testDeveloperPerPageIsNotSilentlyCapped() {
    let result = builder(range(1, 2000))
        .per_page(1500)
        .unwrap()
        .paginate(None)
        .unwrap();

    assert_eq!(1500, result.get_items_per_page());
    assert_eq!(1500, result.count().unwrap());
}

#[test]
fn testSlidingRejectsEmptyWindow() {
    assert_error(
        builder(empty()).sliding(0),
        INVALID_ARGUMENT,
        "size must be >= 1.",
    );
}

#[test]
fn testFixedRejectsEmptyWindow() {
    assert_error(
        builder(empty()).fixed(0),
        INVALID_ARGUMENT,
        "size must be >= 1.",
    );
}

#[test]
fn testSlidingMode() {
    let result = builder(range(1, 200))
        .sliding(7)
        .unwrap()
        .paginate(Some(10))
        .unwrap();

    let links = result.get_pages().unwrap().links().unwrap();
    assert_ne!(0, links.len());
}

#[test]
fn testFixedMode() {
    let result = builder(range(1, 200))
        .fixed(5)
        .unwrap()
        .paginate(Some(3))
        .unwrap();

    let links = result.get_pages().unwrap().links().unwrap();
    assert_ne!(0, links.len());
}

#[test]
fn testFullMode() {
    let result = builder(range(1, 50))
        .per_page(10)
        .unwrap()
        .full(500)
        .unwrap()
        .paginate(Some(3))
        .unwrap();

    let links = result.get_pages().unwrap().links().unwrap();
    // Full mode should show all 5 pages (50 items / 10 per page).
    assert_eq!(5, links.iter().filter(|link| !link.is_gap).count());
}

#[test]
fn testFullRejectsInvalidMaximum() {
    assert_error(
        builder(empty()).full(0),
        INVALID_ARGUMENT,
        "maxPages must be >= 1.",
    );
}

#[test]
fn testLookahead() {
    let result = builder(range(1, 50)).lookahead().paginate(Some(1)).unwrap();

    assert_eq!(None, result.get_total_items().unwrap());
    assert_eq!(None, result.get_total_pages().unwrap());
    assert!(result.has_next().unwrap());
    assert_eq!(20, result.count().unwrap());
}

#[test]
fn testLookaheadCannotBeCombinedWithAnExactTotal() {
    let result = builder(range(1, 50))
        .lookahead()
        .total(Total::Count(50))
        .and_then(|builder| builder.paginate(None));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "lookahead() cannot be combined with total()",
    );
}

#[test]
fn testLookaheadCannotThrowOnAnUnknownLastPage() {
    let result = builder(range(1, 50))
        .lookahead()
        .throw_on_out_of_range()
        .paginate(None);

    assert_error(
        result,
        INVALID_ARGUMENT,
        "lookahead() cannot be combined with throwOnOutOfRange()",
    );
}

/// An anonymous `OffsetAdapterInterface` that supports every source and
/// slices `$items`.
#[derive(Debug)]
struct OffsetOnlyAdapter {
    /// `slice()`'s result.
    items: Vec<Value>,
    /// Whether `supports()` accepts only `stdClass`.
    std_class_only: bool,
}

impl PaginationAdapterInterface for OffsetOnlyAdapter {
    fn supports(&self, source: &Value) -> bool {
        !self.std_class_only
            || matches!(source, Value::Object(object) if object.class() == "stdClass")
    }

    fn as_offset(&self) -> Option<&dyn OffsetAdapterInterface> {
        Some(self)
    }
}

impl OffsetAdapterInterface for OffsetOnlyAdapter {
    fn slice(&self, _source: &Value, _offset: i64, _limit: i64) -> Result<Vec<Value>> {
        Ok(self.items.clone())
    }

    fn count(&self, _source: &Value) -> Result<i64> {
        Ok(i64::try_from(self.items.len()).unwrap_or(i64::MAX))
    }
}

#[test]
fn testLookaheadRejectsAnAdapterWithoutLookaheadSupport() {
    let adapter = OffsetOnlyAdapter {
        items: Vec::new(),
        std_class_only: false,
    };
    let result = PaginationBuilder::new(PaginationBuilderArgs::new(
        std_class(),
        vec![Arc::new(adapter)],
    ))
    .and_then(|builder| builder.lookahead().paginate(None));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "No \"lookahead\" pagination adapter found",
    );
}

#[test]
fn testExplicitAdapterMustSupportTheSelectedMode() {
    let adapter: SharedAdapter = Arc::new(OffsetOnlyAdapter {
        items: Vec::new(),
        std_class_only: false,
    });
    let result = PaginationBuilder::new(PaginationBuilderArgs {
        adapter: Some(adapter),
        ..PaginationBuilderArgs::new(std_class(), Vec::new())
    })
    .and_then(|builder| builder.lookahead().paginate(None));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "does not support \"lookahead\" pagination",
    );
}

/// An anonymous cursor-only adapter for `stdClass` sources.
#[derive(Debug)]
struct CursorOnlyAdapter;

impl PaginationAdapterInterface for CursorOnlyAdapter {
    fn supports(&self, source: &Value) -> bool {
        matches!(source, Value::Object(object) if object.class() == "stdClass")
    }

    fn as_cursor(&self) -> Option<&dyn CursorAdapterInterface> {
        Some(self)
    }
}

impl CursorAdapterInterface for CursorOnlyAdapter {
    fn resolve_cursor_order(
        &self,
        _source: &Value,
        _fields: Option<&[String]>,
        _direction: Option<&str>,
    ) -> Result<CursorOrder> {
        CursorOrder::by_identity("remote-order")
    }

    fn get_cursor_context(&self, _source: &Value, _context: Option<&str>) -> Result<String> {
        Ok("remote-context".to_owned())
    }

    fn slice_with_cursor(
        &self,
        _source: &Value,
        _boundary: Option<&CursorBoundary>,
        _limit: i64,
        _order: &CursorOrder,
    ) -> Result<CursorSlice> {
        Ok(CursorSlice::new(Vec::new(), None, None, false))
    }
}

#[test]
fn testOffsetResolutionSkipsACursorOnlyAdapterForTheSameSource() {
    let offset_adapter = OffsetOnlyAdapter {
        items: vec![Value::from("offset")],
        std_class_only: true,
    };
    let pagination = PaginationBuilder::new(PaginationBuilderArgs::new(
        std_class(),
        vec![Arc::new(CursorOnlyAdapter), Arc::new(offset_adapter)],
    ))
    .unwrap()
    .paginate(None)
    .unwrap();

    assert_eq!(vec![Value::from("offset")], pagination.get_items().unwrap());
}

#[test]
fn testAppends() {
    let result = builder(range(1, 100))
        .query_parameters(&strings(&[("q", "test"), ("sort", "name")]))
        .paginate(Some(1))
        .unwrap();

    let url = result.get_url(2).unwrap();
    assert!(url.contains("q=test"), "{url}");
    assert!(url.contains("sort=name"), "{url}");
}

#[test]
fn testFragment() {
    let result = builder(range(1, 100))
        .fragment("results")
        .paginate(Some(1))
        .unwrap();

    assert!(result.get_url(2).unwrap().contains("#results"));
}

#[test]
fn testWithPath() {
    let result = builder(range(1, 100))
        .path("/admin/posts")
        .paginate(Some(1))
        .unwrap();

    assert!(result.get_url(2).unwrap().starts_with("/admin/posts"));
}

#[test]
fn testQueryParam() {
    let result = builder(range(1, 100))
        .page_parameter("p")
        .unwrap()
        .paginate(Some(1))
        .unwrap();

    let url = result.get_url(2).unwrap();
    assert!(url.contains("p=2"), "{url}");
    assert!(!url.contains("page="), "{url}");
}

#[test]
fn testQueryParameterNameCannotBeEmpty() {
    assert_error(
        builder(empty()).page_parameter(""),
        INVALID_ARGUMENT,
        "must not be empty",
    );
}

#[test]
fn testImmutability() {
    let builder = builder(range(1, 100));
    let modified = builder.per_page(5).unwrap();

    // The builder is immutable.
    let result1 = builder.paginate(None).unwrap();
    let result2 = modified.paginate(None).unwrap();

    assert_eq!(20, result1.get_items_per_page());
    assert_eq!(5, result2.get_items_per_page());
}

#[test]
fn testPaginateThrowsForInvalidPage() {
    assert_error(builder(empty()).paginate(Some(0)), INVALID_ARGUMENT, "");
}

#[test]
fn testDefaultMaximumOffsetAllowsItsBoundary() {
    let pagination = builder(empty())
        .per_page(20)
        .unwrap()
        .paginate(Some(5001))
        .unwrap();

    assert_eq!(5001, pagination.get_current_page());
}

#[test]
fn testDefaultMaximumOffsetRejectsLargerPagesWithCursorGuidance() {
    let result = builder(empty()).per_page(20).unwrap().paginate(Some(5002));

    let class = "Symfony\\UX\\Pagination\\Exception\\OffsetLimitExceededException";
    let Err(error) = result else {
        panic!("an exception was expected");
    };
    assert!(error.is_instance_of(class));
    assert!(error.message().contains("maximum offset of 100000"));
    assert!(
        error
            .message()
            .contains("$paginator->cursor($source)->orderBy(...)->paginate()")
    );
}

#[test]
fn testMaximumOffsetCanBeRaisedExplicitly() {
    let pagination = builder(empty())
        .per_page(20)
        .unwrap()
        .max_offset(120_000)
        .unwrap()
        .paginate(Some(5002))
        .unwrap();

    assert_eq!(5002, pagination.get_current_page());
}

#[test]
fn testMaximumOffsetRejectsIntegerOverflow() {
    let result = builder(empty())
        .per_page(2)
        .unwrap()
        .max_offset(i64::MAX)
        .unwrap()
        .paginate(Some(i64::MAX));

    assert!(matches!(result, Err(Error::OffsetLimitExceeded { .. })));
}

#[test]
fn testMaximumOffsetMustBePositiveOrZero() {
    assert_error(
        builder(empty()).max_offset(-1),
        INVALID_ARGUMENT,
        "maxOffset must be >= 0.",
    );
}

#[test]
fn testThrowsForUnsupportedSource() {
    assert_error(builder(std_class()).paginate(None), INVALID_ARGUMENT, "");
}

#[test]
fn testWithTotalInt() {
    let result = builder(range(1, 100))
        .total(Total::Count(50))
        .unwrap()
        .paginate(Some(1))
        .unwrap();

    assert_eq!(Some(50), result.get_total_items().unwrap());
    assert_eq!(Some(3), result.get_total_pages().unwrap()); // ceil(50 / 20)
    assert_eq!(20, result.count().unwrap()); // Still 20 items on the page.
}

#[test]
fn testWithTotalCallable() {
    let result = builder(range(1, 100))
        .total(Total::callable(|| Ok(Value::Int(42))))
        .unwrap()
        .paginate(Some(1))
        .unwrap();

    assert_eq!(Some(42), result.get_total_items().unwrap());
    assert_eq!(Some(3), result.get_total_pages().unwrap()); // ceil(42 / 20)
}

#[test]
fn testWithTotalCallableThrowsForInvalidReturn() {
    let result = builder(range(1, 100))
        .total(Total::callable(|| Ok(Value::from("invalid"))))
        .unwrap()
        .paginate(Some(1))
        .unwrap();

    assert_error(
        result.get_total_items(),
        INVALID_ARGUMENT,
        "Total callable must return an int",
    );
}

#[test]
fn testWithTotalRejectsNegativeInteger() {
    assert_error(
        builder(empty()).total(Total::Count(-1)),
        INVALID_ARGUMENT,
        "greater than or equal to 0",
    );
}

#[test]
fn testWithTotalAcceptsInvokableService() {
    // An invokable service is a closure.
    let result = builder(range(1, 10))
        .total(Total::callable(|| Ok(Value::Int(73))))
        .unwrap()
        .paginate(None)
        .unwrap();

    assert_eq!(Some(73), result.get_total_items().unwrap());
}

#[test]
fn testWithTotalMaintainsImmutability() {
    let builder = builder(range(1, 100));
    let modified = builder.total(Total::Count(50)).unwrap();

    let result1 = builder.paginate(None).unwrap();
    let result2 = modified.paginate(None).unwrap();

    assert_eq!(Some(100), result1.get_total_items().unwrap());
    assert_eq!(Some(50), result2.get_total_items().unwrap());
}

#[test]
fn testWithTotalCaching() {
    let call_count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&call_count);

    let result = builder(range(1, 100))
        .total(Total::callable(move || {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Int(42))
        }))
        .unwrap()
        .paginate(Some(1))
        .unwrap();

    // The callable runs only once: the total is cached.
    let count1 = result.get_total_items().unwrap();
    let count2 = result.get_total_items().unwrap();

    assert_eq!(Some(42), count1);
    assert_eq!(Some(42), count2);
    assert_eq!(1, call_count.load(Ordering::SeqCst));
}

#[test]
fn testConstructorRejectsPerPageOverflow() {
    let result = PaginationBuilder::new(PaginationBuilderArgs {
        default_per_page: i64::MAX,
        ..PaginationBuilderArgs::new(range(1, 3), array_adapters())
    });

    assert_error(result, INVALID_ARGUMENT, "less than PHP_INT_MAX");
}

#[test]
fn testExposesTheConfiguredPageParameterName() {
    let builder = builder(range(1, 3));

    assert_eq!("page", builder.get_page_parameter_name());
    assert_eq!(
        "p",
        builder
            .page_parameter("p")
            .unwrap()
            .get_page_parameter_name()
    );
}

#[test]
fn testExposesWhetherAnExplicitRouteWasConfigured() {
    let builder = builder(range(1, 3));

    assert!(!builder.has_route());
    assert!(
        builder
            .route("items_list", PhpArray::new())
            .unwrap()
            .has_route()
    );
}

#[test]
fn testWithQueryStringPreservesRequestParams() {
    let mut request = request(strings(&[("q", "search"), ("sort", "name")]));
    request
        .attributes_mut()
        .set("_route", Value::from("item_list"));

    let result = builder_with_request(range(1, 100), stack(request))
        .preserve_query_string()
        .paginate(Some(1))
        .unwrap();
    let url = result.get_url(2).unwrap();

    assert!(url.contains("q=search"), "{url}");
    assert!(url.contains("sort=name"), "{url}");
}

#[test]
fn testWithoutQueryStringDiscardsRequestParams() {
    let request_stack = stack(request(strings(&[("q", "search")])));

    let result = builder_with_request(range(1, 100), request_stack)
        .discard_query_string()
        .paginate(Some(1))
        .unwrap();

    assert_eq!("/?page=2", result.get_url(2).unwrap());
}

#[test]
fn testWithoutQueryParametersExcludesAndDeduplicatesNames() {
    let request_stack = stack(request(strings(&[("q", "search"), ("sort", "name")])));

    let builder = builder_with_request(range(1, 100), request_stack);
    let modified = builder
        .exclude_query_parameters(&["q"])
        .unwrap()
        .exclude_query_parameters(&["q"])
        .unwrap();
    let result = modified.paginate(Some(1)).unwrap();

    assert_eq!("/?sort=name&page=2", result.get_url(2).unwrap());
}

#[test]
fn testWithoutQueryParametersRejectsEmptyName() {
    assert_error(
        builder(empty()).exclude_query_parameters(&[""]),
        INVALID_ARGUMENT,
        "must not be empty",
    );
}

#[test]
fn testRouteWithUrlGenerator() {
    let url_generator = MockUrlGenerator::with_callback(|route, params, _| {
        let query: Vec<String> = params
            .iter()
            .map(|(key, value)| {
                format!(
                    "{}={}",
                    String::from_utf8_lossy(&key.bytes()),
                    value.to_php_string().unwrap_or_default().to_string_lossy()
                )
            })
            .collect();
        Ok(PhpString::from(
            format!("/generated/{route}?{}", query.join("&")).as_str(),
        ))
    });

    let builder = PaginationBuilder::new(PaginationBuilderArgs {
        url_generator: Some(url_generator.shared()),
        ..PaginationBuilderArgs::new(range(1, 100), array_adapters())
    })
    .unwrap();

    let result = builder
        .route("item_list", strings(&[("category", "books")]))
        .unwrap()
        .paginate(Some(1))
        .unwrap();
    let url = result.get_url(2).unwrap();

    assert!(url.contains("item_list"), "{url}");
    assert!(url.contains("category=books"), "{url}");
}

#[test]
fn testPaginateResolvesPageFromRequest() {
    let request_stack = stack(request(strings(&[("page", "3")])));

    let result = builder_with_request(range(1, 100), request_stack)
        .paginate(None)
        .unwrap();

    assert_eq!(3, result.get_current_page());
}

#[test]
fn testEmptyRequestDefaultsToFirstPage() {
    let request_stack = stack(request(PhpArray::new()));

    let result = builder_with_request(range(1, 100), request_stack)
        .paginate(None)
        .unwrap();

    assert_eq!(1, result.get_current_page());
}

#[test]
fn testExplicitPageDoesNotReadTheRequestStack() {
    // The mock request stack is never read: here the stack holds page 7,
    // and the explicit page wins.
    let request_stack = stack(request(strings(&[("page", "7")])));

    let result = builder_with_request(range(1, 100), request_stack)
        .paginate(Some(3))
        .unwrap();

    assert_eq!(3, result.get_current_page());
}

#[test]
fn testExplicitAdapterIsUsedWithoutDiscovery() {
    let adapter: SharedAdapter = Arc::new(ArrayPaginationAdapter::new());
    let result = PaginationBuilder::new(PaginationBuilderArgs {
        adapter: Some(adapter),
        ..PaginationBuilderArgs::new(range(1, 10), Vec::new())
    })
    .unwrap()
    .paginate(None)
    .unwrap();

    assert_eq!(
        ints(&(1..=10).collect::<Vec<_>>()),
        result.get_items().unwrap()
    );
}

#[test]
fn testPaginateResolvesPageFromCustomParam() {
    let request_stack = stack(request(strings(&[("p", "5")])));

    let result = builder_with_request(range(1, 100), request_stack)
        .page_parameter("p")
        .unwrap()
        .paginate(None)
        .unwrap();

    assert_eq!(5, result.get_current_page());
}

#[test]
fn testPaginateResolvesPageFromPathParameter() {
    let request_stack = path_page_stack(PhpArray::new(), "page", Value::Int(4));

    let result = builder_with_request(range(1, 100), request_stack)
        .paginate(None)
        .unwrap();

    assert_eq!(4, result.get_current_page());
}

#[test]
fn testPaginatePathParameterPriorityOverQuery() {
    let request_stack = path_page_stack(strings(&[("page", "2")]), "page", Value::Int(8));

    let result = builder_with_request(range(1, 100), request_stack)
        .paginate(None)
        .unwrap();

    assert_eq!(8, result.get_current_page());
}

#[test]
fn testPaginatePathParameterWithCustomQueryParam() {
    let request_stack = path_page_stack(PhpArray::new(), "p", Value::Int(6));

    let result = builder_with_request(range(1, 100), request_stack)
        .page_parameter("p")
        .unwrap()
        .paginate(None)
        .unwrap();

    assert_eq!(6, result.get_current_page());
}

#[test]
fn testThrowOnOutOfRangeThrowsFromBuilder() {
    let result = builder(range(1, 30))
        .throw_on_out_of_range()
        .paginate(Some(5));

    assert!(matches!(result, Err(Error::OutOfRangePage { .. })));
}

#[test]
fn testThrowOnOutOfRangeDoesNotThrowWhenInRange() {
    let result = builder(range(1, 100))
        .throw_on_out_of_range()
        .paginate(Some(3))
        .unwrap();

    assert_eq!(3, result.get_current_page());
}
