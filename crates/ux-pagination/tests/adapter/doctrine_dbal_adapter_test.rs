//! Port of tests/Adapter/DoctrineDbalAdapterTest.php.
//!
//! A source is a [`DbalQueryBuilderObject`] (what sets up the builder);
//! "the source is not mutated" holds by construction there, and the test
//! checks it the same way.
//!
//! Upstream: symfony/ux-pagination tests/Adapter/DoctrineDbalAdapterTest.php

#![expect(
    clippy::disallowed_types,
    reason = "a source shares its connection (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::json::decode_assoc;
use php_value::object::{EnumCase, StdClass};
use php_value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::query::QueryBuilder;
use php2rust_doctrine_dbal::{Connection, ParameterType};
use rstest::{fixture, rstest};
use symfony_ux_pagination::adapter::{
    CursorAdapterInterface as _, DoctrineDbalAdapter, LookaheadAdapterInterface as _,
    OffsetAdapterInterface as _, PaginationAdapterInterface as _,
};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorOrder};
use symfony_ux_pagination::exception::{INVALID_ARGUMENT_EXCEPTION, RUNTIME_EXCEPTION};

use super::dbal_support::{connection, create_table, fetch_all, insert, source};
use crate::support::{assert_error, column, date, ints, list};

/// `setUp()`'s adapter.
const ADAPTER: DoctrineDbalAdapter = DoctrineDbalAdapter;

/// `setUp()`: the `items` table with 25 rows.
#[fixture]
fn db() -> Arc<Connection> {
    let connection = connection();
    create_table(
        &connection,
        "items",
        &[
            ("id", "integer", &[("autoincrement", Value::Bool(true))]),
            ("category", "string", &[("length", Value::Int(32))]),
            ("name", "string", &[("length", Value::Int(255))]),
        ],
    );

    for id in 1..=25 {
        insert(
            &connection,
            "items",
            &[
                (
                    "category",
                    Value::from(if id % 2 == 0 { "even" } else { "odd" }),
                ),
                ("name", Value::from(format!("Item {id}").as_str())),
            ],
        );
    }

    connection
}

/// An associative array.
fn array(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from(*key), value.clone());
    }
    array
}

/// `query()`: `SELECT id, category, name FROM items`.
fn query(builder: &mut QueryBuilder<'_, Connection>) {
    builder
        .select(&["id", "category", "name"])
        .from("items", None);
}

/// `$this->query()` as a source, then `more`.
fn query_source(
    connection: &Arc<Connection>,
    more: impl for<'c> Fn(&mut QueryBuilder<'c, Connection>) + Send + Sync + 'static,
) -> Value {
    source(connection, move |builder| {
        query(builder);
        more(builder);
    })
}

/// `$this->query()` as a source.
fn plain(connection: &Arc<Connection>) -> Value {
    query_source(connection, |_| {})
}

/// `array_column($items, 'id')`.
fn ids(items: &[Value]) -> Vec<Value> {
    column(items, "id")
}

/// `range($from, $to)` as a list of values.
fn id_range(from: i64, to: i64) -> Vec<Value> {
    (from..=to).map(Value::Int).collect()
}

/// `CursorOrder::byFields(['id'], 'ASC')`.
fn by_id() -> CursorOrder {
    CursorOrder::by_fields(&["id"], "ASC").unwrap()
}

/// `$context[$key]`.
fn at(value: &Value, key: &str) -> Value {
    match value {
        Value::Array(array) => array.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

#[rstest]
fn testSupportsDbalQueryBuilder(db: Arc<Connection>) {
    assert!(ADAPTER.supports(&plain(&db)));
    assert!(!ADAPTER.supports(&list([])));
}

#[rstest]
fn testSlicesWithoutMutatingTheSource(db: Arc<Connection>) {
    let source = query_source(&db, |builder| {
        builder.order_by("id", Some("ASC"));
    });

    let items = ADAPTER.slice(&source, 10, 5).unwrap();

    assert_eq!(ints(&[11, 12, 13, 14, 15]), ids(&items));
    assert_eq!(25, fetch_all(&source).len());
}

#[rstest]
fn testCountsAFilteredQueryAndIgnoresOrderingAndLimits(db: Arc<Connection>) {
    let source = query_source(&db, |builder| {
        builder
            .r#where("category = :category", [])
            .set_parameter("category", "even", ParameterType::String)
            .order_by("id", Some("DESC"))
            .set_first_result(2)
            .set_max_results(Some(3));
    });

    assert_eq!(12, ADAPTER.count(&source).unwrap());
}

#[rstest]
fn testCursorContextFingerprintsSqlParametersTypesAndApplicationContext(db: Arc<Connection>) {
    let source = query_source(&db, |builder| {
        let filters = array(&[
            ("date", date("2026-07-28 12:34:56.123456+02:00")),
            (
                "backed",
                Value::Object(
                    EnumCase::new(
                        "Symfony\\UX\\Pagination\\Tests\\Adapter\\DbalBackedContext",
                        "Books",
                        Some(Value::from("books")),
                    )
                    .object(),
                ),
            ),
            (
                "unit",
                Value::Object(
                    EnumCase::new(
                        "Symfony\\UX\\Pagination\\Tests\\Adapter\\DbalUnitContext",
                        "Catalog",
                        None,
                    )
                    .object(),
                ),
            ),
            ("scalar", Value::Int(10)),
            ("null", Value::Null),
        ]);
        builder
            .r#where("category = :category", [])
            .and_where("id > :filters", [])
            .set_parameter("category", "odd", ParameterType::String)
            .set_parameter("filters", Value::Array(filters), ParameterType::String);
    });

    let context = decode_assoc(
        ADAPTER
            .get_cursor_context(&source, Some("tenant-a"))
            .unwrap()
            .as_bytes(),
        512,
        false,
    )
    .unwrap();

    assert_eq!(
        Value::from(DoctrineDbalAdapter::CLASS),
        at(&context, "adapter")
    );
    assert_eq!(Value::from("tenant-a"), at(&context, "context"));
    let parameters = at(&context, "parameters");
    let Value::Array(parameter_array) = &parameters else {
        panic!("parameters is an array");
    };
    assert_eq!(
        vec![Key::from("category"), Key::from("filters")],
        parameter_array.keys().cloned().collect::<Vec<_>>()
    );
    let category = at(&parameters, "category");
    assert_eq!(
        Value::from(ParameterType::String.name()),
        at(&category, "type")
    );
    assert_eq!(Value::from("odd"), at(&category, "value"));
    let filters = at(&at(&parameters, "filters"), "value");
    assert_eq!(
        Value::from("2026-07-28 12:34:56.123456+02:00"),
        at(&at(&filters, "date"), "value")
    );
    assert_eq!(Value::from("books"), at(&at(&filters, "backed"), "value"));
    assert_eq!(Value::from("Catalog"), at(&at(&filters, "unit"), "name"));

    assert_ne!(
        ADAPTER
            .get_cursor_context(&source, Some("tenant-a"))
            .unwrap(),
        ADAPTER
            .get_cursor_context(&source, Some("tenant-b"))
            .unwrap(),
    );
}

#[rstest]
fn testCursorContextRejectsUnsupportedSources() {
    assert_error(
        ADAPTER.get_cursor_context(&list([]), None),
        INVALID_ARGUMENT_EXCEPTION,
        "",
    );
}

#[rstest]
fn testCursorContextRejectsUnstableParameterValues(db: Arc<Connection>) {
    let source = query_source(&db, |builder| {
        builder.set_parameter(
            "invalid",
            StdClass::object(PhpArray::new()),
            ParameterType::String,
        );
    });

    assert_error(
        ADAPTER.get_cursor_context(&source, None),
        RUNTIME_EXCEPTION,
        "Cannot derive a stable cursor context",
    );
}

#[rstest]
fn testSlicesWithLookahead(db: Arc<Connection>) {
    let source = query_source(&db, |builder| {
        builder.order_by("id", Some("ASC"));
    });

    let (items, has_more) = ADAPTER.slice_with_lookahead(&source, 10, 10).unwrap();

    assert_eq!(id_range(11, 20), ids(&items));
    assert!(has_more);
}

#[rstest]
fn testCursorPaginatesForwardAndBackward(db: Arc<Connection>) {
    let source = plain(&db);
    let order = by_id();

    let first = ADAPTER
        .slice_with_cursor(&source, None, 10, &order)
        .unwrap();
    assert_eq!(id_range(1, 10), ids(&first.items));
    assert!(first.next.is_some());
    assert!(first.previous.is_none());

    let second = ADAPTER
        .slice_with_cursor(&source, first.next.as_ref(), 10, &order)
        .unwrap();
    assert_eq!(id_range(11, 20), ids(&second.items));
    assert!(second.next.is_some());
    assert!(second.previous.is_some());

    let back = ADAPTER
        .slice_with_cursor(&source, second.previous.as_ref(), 10, &order)
        .unwrap();
    assert_eq!(id_range(1, 10), ids(&back.items));
    assert!(back.previous.is_none());
    assert!(back.next.is_some());
}

#[rstest]
fn testCursorDoesNotOverwriteApplicationParameters(db: Arc<Connection>) {
    let source = query_source(&db, |builder| {
        builder
            .r#where("id > :ux_pagination_cursor_0", [])
            .set_parameter("ux_pagination_cursor_0", 8, ParameterType::String);
    });

    let result = ADAPTER
        .slice_with_cursor(&source, Some(&CursorBoundary::new(ints(&[3]))), 2, &by_id())
        .unwrap();

    assert_eq!(ints(&[9, 10]), ids(&result.items));
}

#[rstest]
fn testCursorBackwardFromThirdPageKeepsBothDirections(db: Arc<Connection>) {
    let source = plain(&db);
    let order = by_id();
    let first = ADAPTER
        .slice_with_cursor(&source, None, 10, &order)
        .unwrap();
    let second = ADAPTER
        .slice_with_cursor(&source, first.next.as_ref(), 10, &order)
        .unwrap();
    let third = ADAPTER
        .slice_with_cursor(&source, second.next.as_ref(), 10, &order)
        .unwrap();
    let back = ADAPTER
        .slice_with_cursor(&source, third.previous.as_ref(), 10, &order)
        .unwrap();

    assert_eq!(id_range(11, 20), ids(&back.items));
    assert!(back.previous.is_some());
    assert!(back.next.is_some());
}

#[rstest]
fn testCursorBackwardBeforeFirstItemReturnsAnEmptySlice(db: Arc<Connection>) {
    let result = ADAPTER
        .slice_with_cursor(
            &plain(&db),
            Some(&CursorBoundary::backward(ints(&[1]))),
            10,
            &by_id(),
        )
        .unwrap();

    assert_eq!(0, result.items.len());
    assert!(result.previous.is_none());
    assert!(result.next.is_none());
    assert!(!result.has_next);
}

#[rstest]
fn testCursorSupportsCompositeQualifiedFields(db: Arc<Connection>) {
    let source = source(&db, |builder| {
        builder
            .select(&["i.id", "i.category", "i.name"])
            .from("items", Some("i"));
    });
    let order = CursorOrder::by_fields(&["i.category", "i.id"], "ASC").unwrap();

    let first = ADAPTER.slice_with_cursor(&source, None, 5, &order).unwrap();
    assert_eq!(5, first.items.len());
    assert!(first.next.is_some());

    let second = ADAPTER
        .slice_with_cursor(&source, first.next.as_ref(), 5, &order)
        .unwrap();
    assert_eq!(5, second.items.len());
    assert_ne!(ids(&first.items), ids(&second.items));
}

#[rstest]
fn testCursorRejectsUnsafeFieldNamesAndExistingOrder(db: Arc<Connection>) {
    assert_error(
        ADAPTER.resolve_cursor_order(
            &plain(&db),
            Some(&["id DESC; DELETE".to_owned()]),
            Some("ASC"),
        ),
        INVALID_ARGUMENT_EXCEPTION,
        "Invalid DBAL cursor field",
    );
}

#[rstest]
fn testCursorRejectsInvalidDirection(db: Arc<Connection>) {
    assert_error(
        ADAPTER.resolve_cursor_order(&plain(&db), Some(&["id".to_owned()]), Some("sideways")),
        INVALID_ARGUMENT_EXCEPTION,
        "direction must be \"ASC\" or \"DESC\"",
    );
}

#[rstest]
fn testCursorRejectsAnEmptyFieldList(db: Arc<Connection>) {
    assert_error(
        ADAPTER.resolve_cursor_order(&plain(&db), Some(&[]), Some("ASC")),
        INVALID_ARGUMENT_EXCEPTION,
        "At least one cursor field",
    );
}

#[rstest]
fn testCursorRejectsANonStringField(db: Arc<Connection>) {
    assert_error(
        ADAPTER.resolve_cursor_fields(&plain(&db), &list([Value::Int(42)])),
        INVALID_ARGUMENT_EXCEPTION,
        "must be non-empty strings",
    );
}

#[rstest]
fn testCursorOrderMustBeExplicit(db: Arc<Connection>) {
    assert_error(
        ADAPTER.resolve_cursor_order(&plain(&db), None, None),
        INVALID_ARGUMENT_EXCEPTION,
        "requires an explicit orderBy()",
    );
}

#[rstest]
fn testCursorRejectsAnExistingOrder(db: Arc<Connection>) {
    let source = query_source(&db, |builder| {
        builder.order_by("id", None);
    });

    assert_error(
        ADAPTER.slice_with_cursor(&source, None, 10, &by_id()),
        INVALID_ARGUMENT_EXCEPTION,
        "owns ORDER BY",
    );
}

#[rstest]
fn testCursorRejectsMismatchedBoundary(db: Arc<Connection>) {
    assert_error(
        ADAPTER.slice_with_cursor(
            &plain(&db),
            Some(&CursorBoundary::new(ints(&[1]))),
            10,
            &CursorOrder::by_fields(&["category", "id"], "ASC").unwrap(),
        ),
        INVALID_ARGUMENT_EXCEPTION,
        "Cursor values count does not match",
    );
}

#[rstest]
fn testCursorRejectsAnOpaqueOrder(db: Arc<Connection>) {
    assert_error(
        ADAPTER.slice_with_cursor(
            &plain(&db),
            None,
            10,
            &CursorOrder::by_identity("remote-order").unwrap(),
        ),
        INVALID_ARGUMENT_EXCEPTION,
        "requires a field-based cursor order",
    );
}
