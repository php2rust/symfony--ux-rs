//! Port of tests/CursorPaginationBuilderTest.php.
//!
//! `testDoctrineDbalSourceDerivesContextFromSqlAndParameters` waits for
//! the Doctrine DBAL adapter.
//!
//! Upstream: symfony/ux-pagination tests/CursorPaginationBuilderTest.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters and codecs are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_pagination::adapter::{
    ArrayPaginationAdapter, CursorAdapterInterface, PaginationAdapterInterface, SharedAdapter,
};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorCodec, CursorOrder, CursorSlice};
use symfony_ux_pagination::{
    CursorPaginationBuilder, CursorPaginationBuilderArgs, CursorPaginationInterface, Error,
    PaginationInterface, Paginator, PaginatorArgs, Result,
};

use crate::support::{
    assert_error, assoc, column, create_with, ints, list, request, stack, std_class, url_generator,
};

const INVALID_ARGUMENT: &str = "InvalidArgumentException";
const INVALID_CURSOR: &str = "Symfony\\UX\\Pagination\\Exception\\InvalidCursorException";

/// `new CursorCodec('test-application-secret')`.
fn codec() -> Arc<CursorCodec> {
    Arc::new(CursorCodec::new("test-application-secret").unwrap())
}

/// `new Paginator($adapters, cursorCodec: ...)`.
fn paginator_with(adapters: Vec<SharedAdapter>) -> Paginator {
    Paginator::new(PaginatorArgs {
        cursor_codec: Some(codec()),
        ..PaginatorArgs::new(adapters)
    })
}

/// `paginator($requestStack)`.
fn paginator(request_stack: Option<RequestStack>) -> Paginator {
    Paginator::new(PaginatorArgs {
        request_stack,
        cursor_codec: Some(codec()),
        ..PaginatorArgs::new(vec![Arc::new(ArrayPaginationAdapter::new())])
    })
}

/// `source()`: `['id' => 1..12]`.
fn source() -> Value {
    list((1..=12).map(|id| assoc(&[("id", Value::Int(id))])))
}

/// `->cursor(source())->orderBy('id', 'ASC')->perPage(5)->context($context)`.
fn products(paginator: &Paginator, context: &str) -> CursorPaginationBuilder {
    paginator
        .cursor(source())
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(5)
        .unwrap()
        .context(context)
        .unwrap()
}

/// `range($from, $to)` as values.
fn ids(from: i64, to: i64) -> Vec<Value> {
    (from..=to).map(Value::Int).collect()
}

#[test]
fn testArraySourceRequiresExplicitContext() {
    let result = paginator(None).cursor(source()).unwrap().paginate();

    assert_error(result, "RuntimeException", "");
}

#[test]
fn testBuildsSignedBidirectionalPagination() {
    let page1 = products(&paginator(None), "products").paginate().unwrap();

    assert_eq!(ids(1, 5), column(&page1.get_items().unwrap(), "id"));
    let next = page1.get_next_cursor().unwrap();
    assert!(next.is_some());

    let page2 = products(&paginator(None), "products")
        .cursor(next.as_deref())
        .paginate()
        .unwrap();

    assert_eq!(ids(6, 10), column(&page2.get_items().unwrap(), "id"));
    assert!(page2.get_previous_cursor().unwrap().is_some());
}

#[rstest]
#[case::no_fields(&[], "ASC")]
#[case::empty_field(&["id", ""], "ASC")]
#[case::invalid_direction(&["id"], "sideways")]
fn testRejectsInvalidOrderByArguments(#[case] fields: &[&str], #[case] direction: &str) {
    let result = paginator(None)
        .cursor(source())
        .unwrap()
        .order_by(fields, direction);

    assert_error(result, INVALID_ARGUMENT, "");
}

#[test]
fn testRejectsInvalidPageSize() {
    let result = paginator(None).cursor(source()).unwrap().per_page(0);

    assert_error(result, INVALID_ARGUMENT, "perPage must be >= 1");
}

#[test]
fn testRejectsPageSizeThatWouldOverflowLookahead() {
    let result = paginator(None).cursor(source()).unwrap().per_page(i64::MAX);

    assert_error(result, INVALID_ARGUMENT, "less than PHP_INT_MAX");
}

#[test]
fn testRejectsEmptyCursorParameter() {
    let result = paginator(None)
        .cursor(source())
        .unwrap()
        .cursor_parameter("");

    assert_error(
        result,
        INVALID_ARGUMENT,
        "Cursor parameter name must not be empty",
    );
}

#[test]
fn testConstructorRejectsPerPageOverflow() {
    let result = CursorPaginationBuilder::new(CursorPaginationBuilderArgs {
        default_per_page: i64::MAX,
        ..CursorPaginationBuilderArgs::new(
            source(),
            vec![Arc::new(ArrayPaginationAdapter::new())],
            codec(),
        )
    });

    assert_error(result, INVALID_ARGUMENT, "less than PHP_INT_MAX");
}

#[test]
fn testRejectsEmptyContext() {
    let result = paginator(None).cursor(source()).unwrap().context("");

    assert_error(result, INVALID_ARGUMENT, "Cursor context must not be empty");
}

#[test]
fn testTokenIsBoundToBusinessContext() {
    let token = products(&paginator(None), "tenant-a:products")
        .paginate()
        .unwrap()
        .get_next_cursor()
        .unwrap();

    let builder = products(&paginator(None), "tenant-b:products").cursor(token.as_deref());

    assert_error(builder.paginate(), INVALID_CURSOR, "");
}

#[test]
fn testUrlCompositionPreservesFiltersAndCustomCursorParameter() {
    let request_stack = stack(create_with(
        "/catalog",
        &[("q", "phone"), ("sort", "price")],
    ));
    let mut query = PhpArray::new();
    query.insert("sort", Value::from("name"));

    let pagination = products(&paginator(Some(request_stack)), "products")
        .cursor_parameter("after")
        .unwrap()
        .path("/products")
        .query_parameters(&query)
        .fragment("results")
        .paginate()
        .unwrap();

    let url = pagination.get_next_url().unwrap().unwrap_or_default();
    assert!(url.starts_with("/products?"), "{url}");
    assert!(url.contains("q=phone"), "{url}");
    assert!(url.contains("sort=name"), "{url}");
    assert!(url.contains("after="), "{url}");
    assert!(url.ends_with("#results"), "{url}");
    assert!(!url.contains("cursor="), "{url}");
}

#[test]
fn testRouteAndQueryStringPoliciesAreImmutable() {
    let request_stack = stack(create_with("/source", &[("q", "phone"), ("debug", "1")]));
    let paginator = Paginator::new(PaginatorArgs {
        request_stack: Some(request_stack),
        url_generator: Some(url_generator("catalog", "/{section}")),
        cursor_codec: Some(codec()),
        ..PaginatorArgs::new(vec![Arc::new(ArrayPaginationAdapter::new())])
    });
    let mut params = PhpArray::new();
    params.insert("section", Value::from("products"));
    let builder = products(&paginator, "products")
        .route("catalog", params)
        .unwrap();

    let discarded_url = builder
        .discard_query_string()
        .paginate()
        .unwrap()
        .get_next_url()
        .unwrap()
        .unwrap_or_default();
    let preserved_url = builder
        .discard_query_string()
        .preserve_query_string()
        .exclude_query_parameters(&["debug", "debug"])
        .unwrap()
        .paginate()
        .unwrap()
        .get_next_url()
        .unwrap()
        .unwrap_or_default();

    assert!(discarded_url.starts_with("/products?"), "{discarded_url}");
    assert!(!discarded_url.contains("q="), "{discarded_url}");
    assert!(preserved_url.contains("q=phone"), "{preserved_url}");
    assert!(!preserved_url.contains("debug="), "{preserved_url}");
}

#[test]
fn testReadsAValidCursorFromTheRequest() {
    let first_page = products(&paginator(None), "products").paginate().unwrap();
    let cursor = first_page.get_next_cursor().unwrap().unwrap();

    let request_stack = stack(create_with("/catalog", &[("cursor", &cursor)]));
    let second_page = products(&paginator(Some(request_stack)), "products")
        .paginate()
        .unwrap();

    assert_eq!(Some(cursor), second_page.get_cursor());
    assert_eq!(ids(6, 10), column(&second_page.get_items().unwrap(), "id"));
}

#[rstest]
#[case::empty(Value::from(""))]
#[case::array(list([Value::from("token")]))]
#[case::oversized(Value::from("a".repeat(4097).as_str()))]
fn testRejectsInvalidRequestCursor(#[case] value: Value) {
    let mut query = PhpArray::new();
    query.insert("cursor", value);
    let request_stack = stack(request(query));

    let result = paginator(Some(request_stack))
        .cursor(source())
        .unwrap()
        .context("products")
        .unwrap()
        .paginate();

    assert_error(result, INVALID_CURSOR, "");
}

#[test]
fn testTamperedRequestCursorFailsAtPaginateTime() {
    let token = products(&paginator(None), "products")
        .paginate()
        .unwrap()
        .get_next_cursor()
        .unwrap()
        .unwrap();

    let tampered = &token[..token.len() - 2];
    let request_stack = stack(create_with("/catalog", &[("cursor", tampered)]));

    let result = products(&paginator(Some(request_stack)), "products").paginate();

    assert_error(result, INVALID_CURSOR, "");
}

#[test]
fn testMalformedSignedTokenUsesDomainException() {
    let builder = paginator(None)
        .cursor(source())
        .unwrap()
        .order_by(&["id"], "DESC")
        .unwrap()
        .context("products")
        .unwrap()
        .cursor(Some("not-a-token"));

    assert_error(builder.paginate(), INVALID_CURSOR, "");
}

#[test]
fn testExcludedQueryParameterNameCannotBeEmpty() {
    let result = paginator(None)
        .cursor(source())
        .unwrap()
        .exclude_query_parameters(&[""]);

    assert_error(result, INVALID_ARGUMENT, "must not be empty");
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
fn testRejectsAnAdapterWithoutCursorSupport() {
    let paginator = paginator_with(vec![Arc::new(GenericAdapter)]);

    let result = paginator
        .cursor(source())
        .unwrap()
        .context("products")
        .unwrap()
        .paginate();

    assert_error(
        result,
        INVALID_ARGUMENT,
        "No cursor pagination adapter found",
    );
}

#[test]
fn testRejectsAnUnsupportedSource() {
    let paginator = paginator_with(vec![Arc::new(ArrayPaginationAdapter::new())]);

    let result = paginator
        .cursor(std_class())
        .unwrap()
        .context("products")
        .unwrap()
        .paginate();

    assert_error(
        result,
        INVALID_ARGUMENT,
        "No cursor pagination adapter found",
    );
}

/// An anonymous `CursorAdapterInterface` for `stdClass` sources that owns
/// its order.
#[derive(Debug)]
struct RemoteAdapter {
    /// The `resolveCursorOrder()` identity.
    order: &'static str,
    /// The `getCursorContext()` result.
    context: &'static str,
    /// The only item.
    item: (&'static str, i64),
    /// Whether `resolveCursorOrder()` refuses fields and directions.
    owns_order: bool,
}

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
        if self.owns_order && (fields.is_some() || direction.is_some()) {
            return Err(Error::Thrown {
                class: "LogicException".to_owned(),
                message: "The remote adapter must own its order.".to_owned(),
            });
        }
        CursorOrder::by_identity(self.order)
    }

    fn get_cursor_context(&self, _source: &Value, _context: Option<&str>) -> Result<String> {
        Ok(self.context.to_owned())
    }

    fn slice_with_cursor(
        &self,
        _source: &Value,
        _boundary: Option<&CursorBoundary>,
        _limit: i64,
        _order: &CursorOrder,
    ) -> Result<CursorSlice> {
        let (key, value) = self.item;
        Ok(CursorSlice::new(
            vec![assoc(&[(key, Value::Int(value))])],
            None,
            None,
            false,
        ))
    }
}

#[test]
fn testAdapterOwnedOrderDoesNotRequireOrderBy() {
    let adapter = RemoteAdapter {
        order: "github:pull-requests:created-desc",
        context: "github:owner/repository:pull-requests",
        item: ("number", 1),
        owns_order: true,
    };
    let paginator = paginator_with(vec![Arc::new(adapter)]);

    let pagination = paginator.cursor(std_class()).unwrap().paginate().unwrap();

    assert_eq!(
        vec![assoc(&[("number", Value::Int(1))])],
        pagination.get_items().unwrap()
    );
}

#[test]
fn testCursorResolutionSkipsAMatchingAdapterWithoutCursorCapability() {
    let cursor_adapter = RemoteAdapter {
        order: "remote-order",
        context: "remote-context",
        item: ("id", 42),
        owns_order: false,
    };
    let paginator = paginator_with(vec![Arc::new(GenericAdapter), Arc::new(cursor_adapter)]);

    let items = paginator
        .cursor(std_class())
        .unwrap()
        .paginate()
        .unwrap()
        .get_items()
        .unwrap();

    assert_eq!(ints(&[42]), column(&items, "id"));
    assert_eq!(1, items.len());
}

#[cfg(feature = "doctrine-dbal")]
#[test]
fn testDoctrineDbalSourceDerivesContextFromSqlAndParameters() {
    use symfony_ux_pagination::adapter::DoctrineDbalAdapter;

    use crate::adapter::dbal_support::{connection, execute, insert, source};

    let connection = connection();
    execute(
        &connection,
        "CREATE TABLE product (id INTEGER PRIMARY KEY, category TEXT NOT NULL)",
        vec![],
    );
    for id in 1..=6 {
        insert(
            &connection,
            "product",
            &[
                ("id", Value::Int(id)),
                (
                    "category",
                    Value::from(if id < 5 { "books" } else { "tools" }),
                ),
            ],
        );
    }

    let query = |category: &'static str| {
        source(&connection, move |builder| {
            builder
                .select(&["product.id", "product.category"])
                .from("product", Some("product"))
                .r#where("product.category = :category", [])
                .set_parameter(
                    "category",
                    category,
                    php2rust_doctrine_dbal::ParameterType::String,
                );
        })
    };

    let paginator = paginator_with(vec![Arc::new(DoctrineDbalAdapter)]);
    let first = paginator
        .cursor(query("books"))
        .unwrap()
        .order_by(&["product.id"], "ASC")
        .unwrap()
        .per_page(2)
        .unwrap()
        .paginate()
        .unwrap();

    assert_eq!(ints(&[1, 2]), column(&first.get_items().unwrap(), "id"));
    let cursor = first.get_next_cursor().unwrap();
    assert!(cursor.is_some());

    let changed_query = paginator
        .cursor(query("tools"))
        .unwrap()
        .order_by(&["product.id"], "ASC")
        .unwrap()
        .per_page(2)
        .unwrap()
        .cursor(cursor.as_deref());

    assert_error(changed_query.paginate(), INVALID_CURSOR, "");
}
