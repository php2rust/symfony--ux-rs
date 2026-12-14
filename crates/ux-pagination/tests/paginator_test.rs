//! Port of tests/PaginatorTest.php.
//!
//! Upstream: symfony/ux-pagination tests/PaginatorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters and codecs are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{PhpArray, Value};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_pagination::adapter::{
    ArrayPaginationAdapter, CursorAdapterInterface, PaginationAdapterInterface, SharedAdapter,
};
use symfony_ux_pagination::cursor::{
    CursorBoundary, CursorCodec, CursorCodecInterface, CursorOrder, CursorSlice,
};
use symfony_ux_pagination::php::slice;
use symfony_ux_pagination::{
    CursorPagination, CursorPaginationInterface, Error, NumberedPaginationInterface,
    PaginationBuilder, PaginationInterface, Paginator, PaginatorArgs, PaginatorInterface, Result,
};

use crate::support::{
    assert_error, assoc, column, field, ints, list, range, request, stack, std_class, with_route,
};

const INVALID_ARGUMENT: &str = "InvalidArgumentException";
const RUNTIME: &str = "RuntimeException";

/// `new CursorCodec('test-secret')`.
fn codec() -> Arc<CursorCodec> {
    Arc::new(CursorCodec::new("test-secret").unwrap())
}

/// `[new ArrayPaginationAdapter()]`.
fn array_adapters() -> Vec<SharedAdapter> {
    vec![Arc::new(ArrayPaginationAdapter::new())]
}

/// `setUp()`: the paginator with the array adapter and a codec.
fn paginator() -> Paginator {
    Paginator::new(PaginatorArgs {
        cursor_codec: Some(codec()),
        ..PaginatorArgs::new(array_adapters())
    })
}

/// `new Paginator([new ArrayPaginationAdapter()], ...)` with `args`.
fn paginator_with(args: impl FnOnce(PaginatorArgs) -> PaginatorArgs) -> Paginator {
    Paginator::new(args(PaginatorArgs::new(array_adapters())))
}

/// `[['id' => 1], ..., ['id' => $count]]`.
fn id_source(count: i64) -> Value {
    list((1..=count).map(|id| assoc(&[("id", Value::Int(id))])))
}

/// `[['id' => $i, 'name' => 'Item '.$i], ...]`.
fn named_source(count: i64) -> Value {
    list((1..=count).map(|id| {
        assoc(&[
            ("id", Value::Int(id)),
            ("name", Value::from(format!("Item {id}").as_str())),
        ])
    }))
}

/// `signedCursor($value)`.
fn signed_cursor(value: i64) -> String {
    let fingerprint = CursorOrder::by_fields(&["id"], "ASC")
        .unwrap()
        .get_fingerprint();
    codec()
        .encode(&[Value::Int(value)], true, &fingerprint, "items")
        .unwrap()
}

/// `range(1, $count)` as a PHP list, the source of the callbacks.
fn slicer(items: Vec<Value>) -> impl Fn(i64, i64) -> Result<Value> + Send + Sync + 'static {
    move |offset, limit| Ok(list(slice(items.iter().cloned(), offset, limit)))
}

/// The first item's `id`.
fn first_id(pagination: &CursorPagination) -> Value {
    field(&pagination.get_items().unwrap()[0], "id")
}

/// `new RequestStack()` with `new Request(query: [$name => $value])`.
fn query_stack(name: &str, value: &str) -> RequestStack {
    let mut query = PhpArray::new();
    query.insert(name, Value::from(value));
    stack(request(query))
}

#[test]
fn testImplementsInterface() {
    let paginator = paginator();
    let interface: &dyn PaginatorInterface = &paginator;
    assert_eq!(
        Some(1),
        interface
            .paginate(range(1, 3), None, None)
            .unwrap()
            .get_total_pages()
            .unwrap()
    );
}

#[test]
fn testPaginateArray() {
    let result = paginator()
        .paginate(range(1, 100), Some(1), Some(10))
        .unwrap();

    assert_eq!(1, result.get_current_page());
    assert_eq!(10, result.get_items_per_page());
    assert_eq!(Some(100), result.get_total_items().unwrap());
    assert_eq!(Some(10), result.get_total_pages().unwrap());
    assert_eq!(10, result.count().unwrap());
}

#[test]
fn testPaginateSecondPage() {
    let result = paginator()
        .paginate(range(1, 100), Some(3), Some(20))
        .unwrap();

    assert_eq!(3, result.get_current_page());
    assert_eq!(20, result.get_items_per_page());
    assert_eq!(
        (41..=60).map(Value::Int).collect::<Vec<_>>(),
        result.get_items().unwrap()
    );
}

#[test]
fn testPaginateUsesConfiguredDefaultPerPage() {
    let paginator = paginator_with(|args| PaginatorArgs {
        default_per_page: 50,
        ..args
    });

    let result = paginator.paginate(range(1, 200), Some(1), None).unwrap();

    assert_eq!(50, result.get_items_per_page());
    assert_eq!(50, result.count().unwrap());
    assert_eq!(Some(4), result.get_total_pages().unwrap());
}

#[test]
fn testPaginateUsesConfiguredMaximumOffset() {
    let paginator = paginator_with(|args| PaginatorArgs {
        default_max_offset: 20,
        ..args
    });

    let result = paginator.paginate(range(1, 100), Some(3), Some(20));

    assert!(matches!(result, Err(Error::OffsetLimitExceeded { .. })));
}

#[test]
fn testFromCallbacksUsesConfiguredDefaultPerPage() {
    let paginator = paginator_with(|args| PaginatorArgs {
        default_per_page: 15,
        ..args
    });

    let result = paginator
        .call_from_callbacks(slicer(ints(&(1..=100).collect::<Vec<_>>())), || {
            Ok(Value::Int(100))
        })
        .unwrap()
        .paginate(Some(1))
        .unwrap();

    assert_eq!(15, result.get_items_per_page());
    assert_eq!(15, result.count().unwrap());
}

#[test]
fn testFromCallbacksExposesTheCompleteNumberedBuilder() {
    let count_calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count_calls);

    let result = paginator()
        .call_from_callbacks(slicer(ints(&[1, 2, 3, 4, 5])), move || {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Int(5))
        })
        .unwrap()
        .per_page(2)
        .unwrap()
        .lookahead()
        .paginate(None)
        .unwrap();

    assert_eq!(ints(&[1, 2]), result.get_items().unwrap());
    assert!(result.has_next().unwrap());
    assert_eq!(0, count_calls.load(Ordering::SeqCst));
}

#[test]
fn testFromCallbacksAcceptsInvokableServices() {
    // An invokable service is a closure that owns its items.
    let items = ints(&(1..=10).collect::<Vec<_>>());
    let counted = items.clone();

    let result = paginator()
        .call_from_callbacks(slicer(items), move || {
            Ok(Value::Int(i64::try_from(counted.len()).unwrap()))
        })
        .unwrap()
        .per_page(4)
        .unwrap()
        .paginate(None)
        .unwrap();

    assert_eq!(ints(&[1, 2, 3, 4]), result.get_items().unwrap());
    assert_eq!(Some(10), result.get_total_items().unwrap());
}

#[test]
fn testCursorBuilderUsesConfiguredDefaultPerPage() {
    let paginator = paginator_with(|args| PaginatorArgs {
        default_per_page: 5,
        cursor_codec: Some(codec()),
        ..args
    });

    let result = paginator
        .cursor(id_source(50))
        .unwrap()
        .order_by(&["id"], "DESC")
        .unwrap()
        .context("items")
        .unwrap()
        .paginate()
        .unwrap();

    assert_eq!(5, result.get_items_per_page());
    assert_eq!(5, result.count().unwrap());
}

#[test]
fn testPaginateExplicitPerPageOverridesDefault() {
    let paginator = paginator_with(|args| PaginatorArgs {
        default_per_page: 50,
        ..args
    });

    let result = paginator
        .paginate(range(1, 200), Some(1), Some(10))
        .unwrap();

    assert_eq!(10, result.get_items_per_page());
    assert_eq!(10, result.count().unwrap());
}

#[test]
fn testPaginateThrowsForInvalidPage() {
    assert_error(
        paginator().paginate(range(1, 10), Some(0), None),
        INVALID_ARGUMENT,
        "",
    );
}

#[test]
fn testPaginateThrowsForInvalidPerPage() {
    assert_error(
        paginator().paginate(range(1, 10), Some(1), Some(0)),
        INVALID_ARGUMENT,
        "",
    );
}

#[test]
fn testPaginateThrowsForUnsupportedSource() {
    assert_error(
        paginator().paginate(std_class(), None, None),
        INVALID_ARGUMENT,
        "No \"offset\" pagination adapter",
    );
}

#[test]
fn testQueryReturnsBuilder() {
    let builder: PaginationBuilder = paginator().query(range(1, 50)).unwrap();

    assert_eq!(
        Some(50),
        builder.paginate(None).unwrap().get_total_items().unwrap()
    );
}

#[test]
fn testCursorRequiresConfiguredCodec() {
    let paginator = Paginator::new(PaginatorArgs::new(array_adapters()));

    assert_error(
        paginator.cursor(list([])),
        RUNTIME,
        "requires a CursorCodecInterface",
    );
}

#[test]
fn testCursorBuilderPaginatesAnArray() {
    let result = paginator()
        .cursor(named_source(50))
        .unwrap()
        .order_by(&["id"], "DESC")
        .unwrap()
        .per_page(10)
        .unwrap()
        .context("items")
        .unwrap()
        .paginate()
        .unwrap();

    assert_eq!(10, result.count().unwrap());
    assert!(result.has_next().unwrap());
    assert!(result.get_next_cursor().unwrap().is_some());
}

#[test]
fn testCursorBuilderRequiresAStableApplicationContextForArrays() {
    let result = paginator()
        .cursor(id_source(1))
        .unwrap()
        .order_by(&["id"], "DESC")
        .unwrap()
        .paginate();

    assert_error(result, RUNTIME, "requires an explicit context()");
}

#[test]
fn testCursorBuilderContextRemainsValidWhenTheSourceMutates() {
    let first = paginator()
        .cursor(id_source(15))
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(5)
        .unwrap()
        .context("tenant-a:items")
        .unwrap()
        .paginate()
        .unwrap();

    let mutated = list(
        (1..=15)
            .filter(|id| ![3, 7].contains(id))
            .map(|id| assoc(&[("id", Value::Int(id))])),
    );
    let next = first.get_next_cursor().unwrap();
    let second = paginator()
        .cursor(mutated)
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .cursor(next.as_deref())
        .per_page(5)
        .unwrap()
        .context("tenant-a:items")
        .unwrap()
        .paginate()
        .unwrap();

    assert_eq!(
        ints(&[6, 8, 9, 10, 11]),
        column(&second.get_items().unwrap(), "id")
    );
}

#[test]
fn testCursorBuilderSupportsACustomField() {
    let source = list((1..=30).map(|id| {
        assoc(&[
            ("id", Value::Int(id)),
            ("name", Value::from(format!("Item {id}").as_str())),
            ("position", Value::Int(id * 10)),
        ])
    }));

    let result = paginator()
        .cursor(source.clone())
        .unwrap()
        .order_by(&["position"], "DESC")
        .unwrap()
        .per_page(10)
        .unwrap()
        .context("items")
        .unwrap()
        .paginate()
        .unwrap();

    assert_eq!(10, result.count().unwrap());
    assert!(result.has_next().unwrap());
    let next_cursor = result.get_next_cursor().unwrap();
    assert!(next_cursor.is_some());

    // Navigate to next page using the cursor.
    let page2 = paginator()
        .cursor(source)
        .unwrap()
        .order_by(&["position"], "DESC")
        .unwrap()
        .cursor(next_cursor.as_deref())
        .per_page(10)
        .unwrap()
        .context("items")
        .unwrap()
        .paginate()
        .unwrap();
    assert_eq!(10, page2.count().unwrap());
    assert!(page2.has_next().unwrap());
}

#[test]
fn testCursorBuilderSupportsADirection() {
    let result = paginator()
        .cursor(named_source(25))
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(10)
        .unwrap()
        .context("items")
        .unwrap()
        .paginate()
        .unwrap();

    assert_eq!(10, result.count().unwrap());
    assert!(result.has_next().unwrap());
}

/// An anonymous `CursorAdapterInterface` for `stdClass` sources that owns
/// its order.
#[derive(Debug)]
struct RemoteAdapter;

impl PaginationAdapterInterface for RemoteAdapter {
    fn supports(&self, source: &Value) -> bool {
        matches!(source, Value::Object(object) if object.class() == "stdClass")
    }

    fn as_cursor(&self) -> Option<&dyn CursorAdapterInterface> {
        Some(self)
    }
}

impl CursorAdapterInterface for RemoteAdapter {
    fn resolve_cursor_order(
        &self,
        _source: &Value,
        fields: Option<&[String]>,
        direction: Option<&str>,
    ) -> Result<CursorOrder> {
        if fields.is_some() || direction.is_some() {
            return Err(Error::Thrown {
                class: "LogicException".to_owned(),
                message: "The remote adapter must own its order.".to_owned(),
            });
        }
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
        Ok(CursorSlice::new(ints(&[42]), None, None, false))
    }
}

#[test]
fn testCursorBuilderAllowsAnAdapterOwnedOrder() {
    let paginator = Paginator::new(PaginatorArgs {
        cursor_codec: Some(codec()),
        ..PaginatorArgs::new(vec![Arc::new(RemoteAdapter)])
    });

    let pagination = paginator.cursor(std_class()).unwrap().paginate().unwrap();

    assert_eq!(ints(&[42]), pagination.get_items().unwrap());
}

#[test]
fn testCursorBuilderThrowsForInvalidDirection() {
    let result = paginator()
        .cursor(id_source(1))
        .unwrap()
        .order_by(&["id"], "INVALID");

    assert_error(
        result,
        INVALID_ARGUMENT,
        "direction must be \"ASC\" or \"DESC\"",
    );
}

#[test]
fn testCursorBuilderThrowsForInvalidPerPage() {
    let result = paginator().cursor(id_source(1)).unwrap().per_page(0);

    assert_error(result, INVALID_ARGUMENT, "");
}

#[test]
fn testCursorBuilderThrowsForUnsupportedSource() {
    let result = paginator().cursor(std_class()).unwrap().paginate();

    assert_error(result, INVALID_ARGUMENT, "");
}

#[test]
fn testFromCallbacksThrowsForInvalidPage() {
    let result = paginator()
        .call_from_callbacks(|_, _| Ok(list([])), || Ok(Value::Int(0)))
        .unwrap()
        .paginate(Some(0));

    assert_error(result, INVALID_ARGUMENT, "Page must be >= 1");
}

#[test]
fn testFromCallbacksThrowsForInvalidPerPage() {
    let result = paginator()
        .call_from_callbacks(|_, _| Ok(list([])), || Ok(Value::Int(0)))
        .unwrap()
        .per_page(0);

    assert_error(result, INVALID_ARGUMENT, "perPage must be >= 1");
}

/// `createStub(PaginationAdapterInterface::class)` with `supports()`
/// returning true.
#[derive(Debug)]
struct GenericAdapter;

impl PaginationAdapterInterface for GenericAdapter {
    fn supports(&self, _source: &Value) -> bool {
        true
    }
}

#[test]
fn testCursorBuilderThrowsForNonCursorAdapter() {
    let paginator = Paginator::new(PaginatorArgs {
        cursor_codec: Some(codec()),
        ..PaginatorArgs::new(vec![Arc::new(GenericAdapter)])
    });

    let result = paginator
        .cursor(Value::from("some source"))
        .unwrap()
        .paginate();

    assert_error(
        result,
        INVALID_ARGUMENT,
        "No cursor pagination adapter found",
    );
}

#[test]
fn testPaginateDefaultsToPage1WithoutRequest() {
    let result = paginator().paginate(range(1, 50), None, None).unwrap();

    assert_eq!(1, result.get_current_page());
}

#[test]
fn testPaginateDefaultsToPage1WhenRequestHasNoPageParam() {
    let paginator = paginator_with(|args| PaginatorArgs {
        request_stack: Some(query_stack("sort", "name")),
        ..args
    });

    let result = paginator.paginate(range(1, 50), None, None).unwrap();

    assert_eq!(1, result.get_current_page());
}

#[test]
fn testPaginateResolvesPageFromRequest() {
    let paginator = paginator_with(|args| PaginatorArgs {
        request_stack: Some(query_stack("page", "3")),
        ..args
    });

    let result = paginator.paginate(range(1, 100), None, None).unwrap();

    assert_eq!(3, result.get_current_page());
}

/// `new Request(query: $query)` on route `blog_list` with the `page`
/// path parameter.
fn path_page_stack(query: PhpArray, page: i64) -> RequestStack {
    let mut params = PhpArray::new();
    params.insert("page", Value::Int(page));
    let mut request = with_route(request(query), "blog_list", params);
    request.attributes_mut().set("page", Value::Int(page));
    stack(request)
}

#[test]
fn testPaginateResolvesPageFromPathParameter() {
    let paginator = paginator_with(|args| PaginatorArgs {
        request_stack: Some(path_page_stack(PhpArray::new(), 5)),
        ..args
    });

    let result = paginator.paginate(range(1, 100), None, None).unwrap();

    assert_eq!(5, result.get_current_page());
}

#[test]
fn testPaginatePathParameterTakesPriorityOverQueryParameter() {
    let mut query = PhpArray::new();
    query.insert("page", Value::from("2"));
    let paginator = paginator_with(|args| PaginatorArgs {
        request_stack: Some(path_page_stack(query, 7)),
        ..args
    });

    let result = paginator.paginate(range(1, 100), None, None).unwrap();

    assert_eq!(7, result.get_current_page());
}

#[test]
fn testPaginateExplicitPageOverridesPathParameter() {
    // The mock request stack is never read: here the stack holds page 7,
    // and the explicit page wins.
    let paginator = paginator_with(|args| PaginatorArgs {
        request_stack: Some(path_page_stack(PhpArray::new(), 7)),
        ..args
    });

    let result = paginator.paginate(range(1, 100), Some(3), None).unwrap();

    assert_eq!(3, result.get_current_page());
}

#[test]
fn testCursorBuilderReadsCursorFromRequest() {
    let cursor = signed_cursor(10);
    let paginator = paginator_with(|args| PaginatorArgs {
        request_stack: Some(query_stack("cursor", &cursor)),
        cursor_codec: Some(codec()),
        ..args
    });

    let result = paginator
        .cursor(id_source(30))
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(5)
        .unwrap()
        .context("items")
        .unwrap()
        .paginate()
        .unwrap();

    assert_eq!(Some(cursor), result.get_cursor());
    assert_eq!(Value::Int(11), first_id(&result));
}

#[test]
fn testCursorBuilderExplicitCursorWinsOverRequest() {
    let request_cursor = signed_cursor(10);
    let explicit_cursor = signed_cursor(20);
    let paginator = paginator_with(|args| PaginatorArgs {
        request_stack: Some(query_stack("cursor", &request_cursor)),
        cursor_codec: Some(codec()),
        ..args
    });

    let result = paginator
        .cursor(id_source(30))
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .cursor(Some(&explicit_cursor))
        .per_page(5)
        .unwrap()
        .context("items")
        .unwrap()
        .paginate()
        .unwrap();

    assert_eq!(Value::Int(21), first_id(&result));
}

#[test]
fn testCursorBuilderUsesConfiguredCursorParameter() {
    let cursor = signed_cursor(10);
    let paginator = paginator_with(|args| PaginatorArgs {
        request_stack: Some(query_stack("after", &cursor)),
        default_cursor_param: "after".to_owned(),
        cursor_codec: Some(codec()),
        ..args
    });

    let result = paginator
        .cursor(id_source(30))
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(5)
        .unwrap()
        .context("items")
        .unwrap()
        .paginate()
        .unwrap();

    // Read from ?after=... and generated URLs use the same parameter.
    assert_eq!(Value::Int(11), first_id(&result));
    assert!(
        result
            .get_next_url()
            .unwrap()
            .unwrap_or_default()
            .contains("after=")
    );
}

#[test]
fn testPaginateAllowsExplicitPerPageAboveBuilderGuard() {
    let paginator = Paginator::new(PaginatorArgs::new(array_adapters()));

    let result = paginator
        .paginate(range(1, 5000), Some(1), Some(2000))
        .unwrap();

    assert_eq!(2000, result.get_items_per_page());
    assert_eq!(2000, result.get_items().unwrap().len());
}
