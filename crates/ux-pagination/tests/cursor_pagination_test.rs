//! Port of tests/CursorPaginationTest.php.
//!
//! Upstream: symfony/ux-pagination tests/CursorPaginationTest.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters and codecs are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{Key, Value};
use symfony_ux_pagination::adapter::{
    ArrayPaginationAdapter, CursorAdapterInterface, PaginationAdapterInterface,
};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorCodec, CursorOrder, CursorSlice};
use symfony_ux_pagination::navigation::PaginationUrlGenerator;
use symfony_ux_pagination::{
    CursorPagination, CursorPaginationArgs, CursorPaginationInterface, PaginationInterface, Result,
};

use crate::support::{assert_error, assoc, field, ints, items_source, list, std_class};

/// `createCursorPagination($source, $cursor, $perPage)`: the arguments.
fn args(source: Value, cursor: Option<&str>, per_page: i64) -> CursorPaginationArgs {
    CursorPaginationArgs::new(
        source,
        Arc::new(ArrayPaginationAdapter::new()),
        cursor,
        per_page,
        CursorOrder::by_fields(&["id"], "ASC").unwrap(),
        Arc::new(CursorCodec::new("test-secret").unwrap()),
        "test",
        PaginationUrlGenerator::with_base_path("/items"),
    )
}

/// `createCursorPagination($source, $cursor, $perPage)`.
fn create(source: Value, cursor: Option<&str>, per_page: i64) -> CursorPagination {
    CursorPagination::new(args(source, cursor, per_page)).unwrap()
}

/// `$items[$i]['id']`.
fn id(items: &[Value], i: usize) -> Value {
    field(&items[i], "id")
}

/// `$array[$key]`.
fn at(array: &php_value::PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap()
}

#[test]
fn testItemsFirstPage() {
    let pagination = create(items_source(50), None, 10);

    let items = pagination.get_items().unwrap();
    assert_eq!(10, items.len());
    assert_eq!(Value::Int(1), id(&items, 0));
    assert_eq!(Value::Int(10), id(&items, 9));
}

#[test]
fn testIterateReturnsItems() {
    let pagination = create(items_source(5), None, 10);

    let items = pagination.get_iterator().unwrap();

    assert_eq!(5, items.len());
}

#[test]
fn testCountReturnsItemsOnThisPage() {
    let pagination = create(items_source(25), None, 10);

    assert_eq!(10, pagination.count().unwrap());
}

#[test]
fn testThroughTransformsItems() {
    let pagination = create(items_source(3), None, 10);
    let doubled = pagination
        .map(|item| {
            let Value::Array(mut array) = item else {
                unreachable!()
            };
            array.insert("doubled", Value::Bool(true));
            Value::Array(array)
        })
        .unwrap();

    assert_eq!(
        Value::Bool(true),
        field(&doubled.get_items().unwrap()[0], "doubled")
    );
    let Value::Array(first) = &pagination.get_items().unwrap()[0] else {
        unreachable!()
    };
    assert!(!first.contains_key(&Key::from("doubled")));
}

/// A cursor adapter that counts its `sliceWithCursor()` calls.
#[derive(Debug, Default)]
struct CountingCursorAdapter {
    calls: AtomicUsize,
}

impl PaginationAdapterInterface for CountingCursorAdapter {
    fn supports(&self, _source: &Value) -> bool {
        true
    }

    fn as_cursor(&self) -> Option<&dyn CursorAdapterInterface> {
        Some(self)
    }
}

impl CursorAdapterInterface for CountingCursorAdapter {
    fn get_cursor_context(&self, _source: &Value, context: Option<&str>) -> Result<String> {
        Ok(context.unwrap_or("test").to_owned())
    }

    fn resolve_cursor_order(
        &self,
        _source: &Value,
        _fields: Option<&[String]>,
        _direction: Option<&str>,
    ) -> Result<CursorOrder> {
        CursorOrder::by_identity("test-order")
    }

    fn slice_with_cursor(
        &self,
        _source: &Value,
        _boundary: Option<&CursorBoundary>,
        _limit: i64,
        _order: &CursorOrder,
    ) -> Result<CursorSlice> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(CursorSlice::new(ints(&[1]), None, None, false))
    }
}

#[test]
fn testMapTransformsItemsToAnotherTypeAndFetchesOnlyTheClone() {
    let adapter = Arc::new(CountingCursorAdapter::default());
    let pagination = CursorPagination::new(CursorPaginationArgs::new(
        std_class(),
        Arc::clone(&adapter) as Arc<dyn PaginationAdapterInterface>,
        None,
        10,
        CursorOrder::by_identity("test-order").unwrap(),
        Arc::new(CursorCodec::new("test-secret").unwrap()),
        "test",
        PaginationUrlGenerator::with_base_path("/items"),
    ))
    .unwrap();

    let mapped = pagination
        .map(|item| {
            let Value::Int(i) = item else { unreachable!() };
            Value::from(format!("item-{i}").as_str())
        })
        .unwrap();
    assert_eq!(vec![Value::from("item-1")], mapped.get_items().unwrap());
    assert_eq!(1, adapter.calls.load(Ordering::SeqCst));
}

#[test]
fn testFailedFetchIsNotCachedAsAnEmptyPage() {
    let pagination = create(items_source(5), Some("invalid"), 10);
    let mut failures = 0;

    for _attempt in 0..2 {
        let error = pagination
            .get_items()
            .expect_err("An invalid cursor must fail on every fetch attempt.");
        if error.is_instance_of("Symfony\\UX\\Pagination\\Exception\\InvalidCursorException") {
            failures += 1;
        }
    }

    assert_eq!(2, failures);
}

#[test]
fn testPerPage() {
    let pagination = create(items_source(50), None, 25);

    assert_eq!(25, pagination.get_items_per_page());
}

#[test]
fn testPerPageMustBePositive() {
    assert_error(
        CursorPagination::new(args(list([]), None, 0)),
        "Symfony\\UX\\Pagination\\Exception\\InvalidArgumentException",
        "perPage must be >= 1.",
    );
}

#[test]
fn testPerPageMustNotOverflowLookahead() {
    assert_error(
        CursorPagination::new(args(list([]), None, i64::MAX)),
        "Symfony\\UX\\Pagination\\Exception\\InvalidArgumentException",
        "less than PHP_INT_MAX",
    );
}

#[test]
fn testCursorIsNullForFirstPage() {
    let pagination = create(items_source(50), None, 10);

    assert_eq!(None, pagination.get_cursor());
}

#[test]
fn testIsEmpty() {
    let pagination = create(list([]), None, 10);

    assert!(pagination.is_empty().unwrap());
}

#[test]
fn testHasNextWhenMoreItemsExist() {
    let pagination = create(items_source(50), None, 10);

    assert!(pagination.has_next().unwrap());
}

#[test]
fn testHasNextIsFalseOnLastPage() {
    let pagination = create(items_source(5), None, 10);

    assert!(!pagination.has_next().unwrap());
}

#[test]
fn testHasPreviousOnFirstPage() {
    let pagination = create(items_source(50), None, 10);

    assert!(!pagination.has_previous().unwrap());
    assert_eq!(None, pagination.get_previous_url().unwrap());
}

#[test]
fn testHasPreviousOnSecondPage() {
    let source = items_source(50);

    // First page
    let page1 = create(source.clone(), None, 10);
    let next_cursor = page1.get_next_cursor().unwrap().unwrap();

    // Second page
    let page2 = create(source, Some(&next_cursor), 10);
    assert!(page2.has_previous().unwrap());
}

#[test]
fn testNextCursorProvided() {
    let pagination = create(items_source(50), None, 10);

    assert!(pagination.get_next_cursor().unwrap().is_some());
}

#[test]
fn testNextCursorNullOnLastPage() {
    let pagination = create(items_source(5), None, 10);

    assert_eq!(None, pagination.get_next_cursor().unwrap());
}

#[test]
fn testCursorPaginationFlow() {
    let source = items_source(25);

    // Page 1: items 1-10
    let page1 = create(source.clone(), None, 10);
    let items = page1.get_items().unwrap();
    assert_eq!(Value::Int(1), id(&items, 0));
    assert_eq!(Value::Int(10), id(&items, 9));
    assert!(page1.has_next().unwrap());

    // Page 2: items 11-20
    let page2 = create(
        source.clone(),
        page1.get_next_cursor().unwrap().as_deref(),
        10,
    );
    let items = page2.get_items().unwrap();
    assert_eq!(Value::Int(11), id(&items, 0));
    assert_eq!(Value::Int(20), id(&items, 9));
    assert!(page2.has_next().unwrap());

    // Page 3: items 21-25
    let page3 = create(source, page2.get_next_cursor().unwrap().as_deref(), 10);
    let items = page3.get_items().unwrap();
    assert_eq!(5, items.len());
    assert_eq!(Value::Int(21), id(&items, 0));
    assert!(!page3.has_next().unwrap());
    assert_eq!(None, page3.get_next_cursor().unwrap());
}

#[test]
fn testNextUrlProvided() {
    let pagination = create(items_source(50), None, 10);

    let next_url = pagination.get_next_url().unwrap().unwrap();
    assert!(next_url.contains("cursor="));
}

#[test]
fn testNextUrlNullOnLastPage() {
    let pagination = create(items_source(5), None, 10);

    assert_eq!(None, pagination.get_next_url().unwrap());
}

#[test]
fn testPreviousUrlOnSecondPage() {
    let source = items_source(50);
    let page1 = create(source.clone(), None, 10);
    let page2 = create(source, page1.get_next_cursor().unwrap().as_deref(), 10);

    let previous_url = page2.get_previous_url().unwrap().unwrap();
    assert!(previous_url.contains("cursor="));
}

#[test]
fn testJsonSerialize() {
    let pagination = create(items_source(50), None, 10);

    let json = pagination.json_serialize().unwrap();

    let Value::Array(items) = at(&json, "items") else {
        unreachable!()
    };
    assert_eq!(10, items.len());
    assert_eq!(Value::Int(10), at(&json, "per_page"));
    assert_eq!(Value::Null, at(&json, "cursor"));
    assert_ne!(Value::Null, at(&json, "next_cursor"));
    assert_eq!(Value::Null, at(&json, "previous_cursor"));
    assert_eq!(Value::Bool(true), at(&json, "has_next"));
    assert_eq!(Value::Bool(false), at(&json, "has_previous"));
    assert!(!json.contains_key(&Key::from("has_more")));
    let Value::Array(links) = at(&json, "links") else {
        unreachable!()
    };
    assert_eq!(Value::Null, at(&links, "prev"));
    assert_ne!(Value::Null, at(&links, "next"));
}

#[test]
fn testInfo() {
    let pagination = create(items_source(50), None, 10);

    assert_eq!("Showing 10 items", pagination.get_info().unwrap());
}

#[test]
fn testInfoLastPage() {
    let pagination = create(items_source(5), None, 10);

    assert_eq!(
        "Showing 5 items (last page)",
        pagination.get_info().unwrap()
    );
}

#[test]
fn testInfoEmpty() {
    let pagination = create(list([]), None, 10);

    assert_eq!("No items", pagination.get_info().unwrap());
}

#[test]
fn testItemsAreLazyLoaded() {
    let pagination = create(items_source(50), None, 10);

    // Items are not fetched at construction -- only when accessed
    // We verify by checking count() triggers the fetch
    assert_eq!(10, pagination.count().unwrap());
}

#[test]
fn testCursorUrl() {
    let pagination = create(items_source(50), None, 10);

    let url = pagination.get_cursor_url("abc123").unwrap();

    assert!(url.contains("cursor=abc123"));
}

#[test]
fn testPerPageOfOneWalksItemByItem() {
    let item = |i: i64| {
        assoc(&[
            ("id", Value::Int(i)),
            ("name", Value::from(format!("Item {i}").as_str())),
        ])
    };
    let first = create(items_source(3), None, 1);

    assert_eq!(vec![item(1)], first.get_items().unwrap());
    assert!(first.has_next().unwrap());
    assert!(!first.has_previous().unwrap());

    let second = create(
        items_source(3),
        first.get_next_cursor().unwrap().as_deref(),
        1,
    );

    assert_eq!(vec![item(2)], second.get_items().unwrap());
    assert!(second.has_next().unwrap());
    assert!(second.has_previous().unwrap());

    let last = create(
        items_source(3),
        second.get_next_cursor().unwrap().as_deref(),
        1,
    );

    assert_eq!(vec![item(3)], last.get_items().unwrap());
    assert!(!last.has_next().unwrap());
    assert!(last.has_previous().unwrap());
}
