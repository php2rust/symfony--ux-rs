//! Port of tests/Adapter/ArrayPaginationAdapterTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Adapter/ArrayPaginationAdapterTest.php

use php_value::Value;
use symfony_ux_pagination::adapter::{
    ArrayPaginationAdapter, CursorAdapterInterface, LookaheadAdapterInterface,
    OffsetAdapterInterface, PaginationAdapterInterface,
};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorDirection, CursorOrder, CursorSlice};

use crate::support::{
    assert_error, assoc, date, field, ints, items_source, list, range, std_class,
};

/// `setUp()`: the adapter.
const ADAPTER: ArrayPaginationAdapter = ArrayPaginationAdapter::new();

/// `$this->defaultOrder`.
fn default_order() -> CursorOrder {
    CursorOrder::by_fields(&["id"], "ASC").unwrap()
}

/// `$slice->items[$i]['id']`.
fn id(slice: &CursorSlice, i: usize) -> Value {
    field(&slice.items[i], "id")
}

/// `sliceWithCursor($source, $boundary, $limit, $order)`.
fn cursor_slice(
    source: &Value,
    boundary: Option<&CursorBoundary>,
    limit: i64,
    order: &CursorOrder,
) -> CursorSlice {
    ADAPTER
        .slice_with_cursor(source, boundary, limit, order)
        .unwrap()
}

#[test]
fn testSupportsArrays() {
    assert!(ADAPTER.supports(&list(ints(&[1, 2, 3]))));
    assert!(ADAPTER.supports(&list([])));
    assert!(!ADAPTER.supports(&Value::from("string")));
    assert!(!ADAPTER.supports(&Value::Int(42)));
    assert!(!ADAPTER.supports(&std_class()));
}

#[test]
fn testCount() {
    assert_eq!(0, ADAPTER.count(&list([])).unwrap());
    assert_eq!(3, ADAPTER.count(&list(ints(&[1, 2, 3]))).unwrap());
    assert_eq!(100, ADAPTER.count(&range(1, 100)).unwrap());
}

#[test]
fn testCursorContextUsesTheExplicitApplicationContext() {
    assert_eq!(
        "tenant-a:products",
        ADAPTER
            .get_cursor_context(&list([]), Some("tenant-a:products"))
            .unwrap()
    );
}

#[test]
fn testCursorContextRequiresAnArraySource() {
    assert_error(
        ADAPTER.get_cursor_context(&std_class(), Some("products")),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testCursorContextRequiresAnExplicitContext() {
    assert_error(
        ADAPTER.get_cursor_context(&list([]), None),
        "RuntimeException",
        "requires an explicit context()",
    );
}

#[test]
fn testCursorFieldsRequireAnArraySource() {
    assert_error(
        ADAPTER.resolve_cursor_fields(&std_class(), &["id"]),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testCursorFieldsRejectAnEmptyOrder() {
    assert_error(
        ADAPTER.resolve_cursor_fields::<&str>(&list([]), &[]),
        "InvalidArgumentException",
        "At least one non-empty cursor field",
    );
}

#[test]
fn testCursorFieldsAreNormalizedToAList() {
    assert_eq!(
        vec!["id".to_owned()],
        ADAPTER.resolve_cursor_fields(&list([]), &["id"]).unwrap()
    );
}

#[test]
fn testCursorOrderMustBeExplicit() {
    assert_error(
        ADAPTER.resolve_cursor_order(&list([]), None, None),
        "InvalidArgumentException",
        "requires an explicit orderBy()",
    );
}

#[test]
fn testCursorOrderIsResolvedFromFieldsAndDirection() {
    let order = ADAPTER
        .resolve_cursor_order(&list([]), Some(&["id".to_owned()]), Some("desc"))
        .unwrap();

    assert_eq!(Some(&["id".to_owned()][..]), order.get_fields());
    assert_eq!(Some(CursorDirection::Desc), order.get_direction());
}

#[test]
fn testSlice() {
    let items = range(1, 50);

    assert_eq!(ints(&[1, 2, 3, 4, 5]), ADAPTER.slice(&items, 0, 5).unwrap());
    assert_eq!(
        ints(&[11, 12, 13, 14, 15]),
        ADAPTER.slice(&items, 10, 5).unwrap()
    );
    assert_eq!(
        ints(&[46, 47, 48, 49, 50]),
        ADAPTER.slice(&items, 45, 5).unwrap()
    );
}

#[test]
fn testSliceBeyondEnd() {
    let items = list(ints(&[1, 2, 3]));

    assert_eq!(ints(&[3]), ADAPTER.slice(&items, 2, 5).unwrap());
    assert_eq!(ints(&[]), ADAPTER.slice(&items, 10, 5).unwrap());
}

#[test]
fn testSliceWithLookahead() {
    let items = range(1, 50);

    // Page 1 of 10 items: should have more
    let (slice, has_more) = ADAPTER.slice_with_lookahead(&items, 0, 10).unwrap();
    assert_eq!(10, slice.len());
    assert!(has_more);

    // Last page: should not have more
    let (slice, has_more) = ADAPTER.slice_with_lookahead(&items, 40, 10).unwrap();
    assert_eq!(10, slice.len());
    assert!(!has_more);

    // Partial last page
    let (slice, has_more) = ADAPTER.slice_with_lookahead(&items, 45, 10).unwrap();
    assert_eq!(5, slice.len());
    assert!(!has_more);
}

#[test]
fn testCountThrowsForNonArray() {
    assert_error(
        ADAPTER.count(&Value::from("not an array")),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testSliceThrowsForNonArray() {
    assert_error(
        ADAPTER.slice(&Value::from("not an array"), 0, 10),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testSliceWithLookaheadThrowsForNonArray() {
    assert_error(
        ADAPTER.slice_with_lookahead(&Value::from("not an array"), 0, 10),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testSliceWithCursorFirstPage() {
    let source = items_source(30);

    let result = cursor_slice(&source, None, 10, &default_order());

    assert_eq!(10, result.items.len());
    assert_eq!(Value::Int(1), id(&result, 0));
    assert!(result.has_next);
    assert!(result.next.is_some());
    assert!(result.previous.is_none());
}

#[test]
fn testSliceWithCursorRejectsInvalidDirection() {
    assert_error(
        CursorOrder::by_fields(&["id"], "sideways"),
        "InvalidArgumentException",
        "direction must be \"ASC\" or \"DESC\"",
    );
}

#[test]
fn testSliceWithCursorSecondPage() {
    let source = items_source(30);

    // Get first page cursor
    let page1 = cursor_slice(&source, None, 10, &default_order());
    let cursor = page1.next.unwrap();

    // Second page
    let page2 = cursor_slice(&source, Some(&cursor), 10, &default_order());

    assert_eq!(10, page2.items.len());
    assert_eq!(Value::Int(11), id(&page2, 0));
    assert!(page2.has_next);
    assert!(page2.previous.is_some());
    assert_ne!(Some(&cursor), page2.previous.as_ref());
}

#[test]
fn testSliceWithCursorBackwardReturnsPreviousPage() {
    let source = items_source(30);

    let page1 = cursor_slice(&source, None, 10, &default_order());
    let page2 = cursor_slice(&source, page1.next.as_ref(), 10, &default_order());
    assert_eq!(Value::Int(11), id(&page2, 0));

    // Navigate backward: must land on page 1 items, in display order
    let back = cursor_slice(&source, page2.previous.as_ref(), 10, &default_order());

    assert_eq!(10, back.items.len());
    assert_eq!(Value::Int(1), id(&back, 0));
    assert_eq!(Value::Int(10), id(&back, 9));
    // First page again: nothing before it
    assert!(back.previous.is_none());
    // The page we came from is the next page
    assert!(back.next.is_some());
    let forward_again = cursor_slice(&source, back.next.as_ref(), 10, &default_order());
    assert_eq!(Value::Int(11), id(&forward_again, 0));
}

#[test]
fn testSliceWithCursorBackwardFromMiddleKeepsPreviousCursor() {
    let source = items_source(30);

    let page1 = cursor_slice(&source, None, 10, &default_order());
    let page2 = cursor_slice(&source, page1.next.as_ref(), 10, &default_order());
    let page3 = cursor_slice(&source, page2.next.as_ref(), 10, &default_order());
    assert_eq!(Value::Int(21), id(&page3, 0));

    // Back to page 2: a previous page (page 1) still exists
    let back = cursor_slice(&source, page3.previous.as_ref(), 10, &default_order());

    assert_eq!(Value::Int(11), id(&back, 0));
    assert_eq!(Value::Int(20), id(&back, 9));
    assert!(back.previous.is_some());
}

#[test]
fn testSliceWithCursorDateTimeField() {
    let source = list([
        assoc(&[
            ("id", Value::Int(1)),
            ("createdAt", date("2024-01-01 10:00:00")),
        ]),
        assoc(&[
            ("id", Value::Int(2)),
            ("createdAt", date("2024-02-01 10:00:00")),
        ]),
        assoc(&[
            ("id", Value::Int(3)),
            ("createdAt", date("2024-03-01 10:00:00")),
        ]),
    ]);

    let order = CursorOrder::by_fields(&["createdAt"], "ASC").unwrap();
    let page1 = cursor_slice(&source, None, 2, &order);

    assert_eq!(2, page1.items.len());
    assert_eq!(Value::Int(1), id(&page1, 0));
    assert!(page1.next.is_some());

    let page2 = cursor_slice(&source, page1.next.as_ref(), 2, &order);

    assert_eq!(1, page2.items.len());
    assert_eq!(Value::Int(3), id(&page2, 0));
}

#[test]
fn testCursorDateTimesAreOrderedByInstantAcrossTimezones() {
    let source = list([
        // 22:30 UTC: lexicographically later before UTC normalization.
        assoc(&[
            ("id", Value::Int(1)),
            ("createdAt", date("2024-01-01 00:30:00+02:00")),
        ]),
        // 23:00 UTC.
        assoc(&[
            ("id", Value::Int(2)),
            ("createdAt", date("2023-12-31 23:00:00+00:00")),
        ]),
    ]);

    let order = CursorOrder::by_fields(&["createdAt"], "ASC").unwrap();
    let first = cursor_slice(&source, None, 1, &order);
    let ids = |slice: &CursorSlice| {
        slice
            .items
            .iter()
            .map(|i| field(i, "id"))
            .collect::<Vec<_>>()
    };
    assert_eq!(ints(&[1]), ids(&first));
    assert!(first.next.is_some());

    let second = cursor_slice(&source, first.next.as_ref(), 1, &order);
    assert_eq!(ints(&[2]), ids(&second));
}

#[test]
fn testSliceWithCursorLastPage() {
    let source = items_source(15);

    let page1 = cursor_slice(&source, None, 10, &default_order());
    let page2 = cursor_slice(&source, page1.next.as_ref(), 10, &default_order());

    assert_eq!(5, page2.items.len());
    assert!(!page2.has_next);
    assert!(page2.next.is_none());
}

#[test]
fn testSliceWithCursorDescDirection() {
    let source = items_source(20);

    let result = cursor_slice(
        &source,
        None,
        5,
        &CursorOrder::by_fields(&["id"], "DESC").unwrap(),
    );

    assert_eq!(5, result.items.len());
    // DESC order: highest IDs first
    assert_eq!(Value::Int(20), id(&result, 0));
    assert!(result.has_next);
}

#[test]
fn testSliceWithCursorMultipleFields() {
    let source = list([
        assoc(&[("id", Value::Int(1)), ("price", Value::Float(10.0))]),
        assoc(&[("id", Value::Int(2)), ("price", Value::Float(10.0))]),
        assoc(&[("id", Value::Int(3)), ("price", Value::Float(20.0))]),
        assoc(&[("id", Value::Int(4)), ("price", Value::Float(20.0))]),
        assoc(&[("id", Value::Int(5)), ("price", Value::Float(30.0))]),
    ]);

    let result = cursor_slice(
        &source,
        None,
        3,
        &CursorOrder::by_fields(&["price", "id"], "ASC").unwrap(),
    );

    assert_eq!(3, result.items.len());
    assert!(result.has_next);
}

#[test]
fn testSliceWithCursorMismatchedFieldsThrows() {
    let source = list([assoc(&[
        ("id", Value::Int(1)),
        ("price", Value::Float(10.0)),
    ])]);

    let cursor = CursorBoundary::new(ints(&[1]));

    assert_error(
        ADAPTER.slice_with_cursor(
            &source,
            Some(&cursor),
            10,
            &CursorOrder::by_fields(&["price", "id"], "ASC").unwrap(),
        ),
        "InvalidArgumentException",
        "Cursor values count does not match",
    );
}

#[test]
fn testSliceWithCursorThrowsForNonArray() {
    assert_error(
        ADAPTER.slice_with_cursor(&Value::from("not an array"), None, 10, &default_order()),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testSliceWithCursorRejectsAnOpaqueOrder() {
    assert_error(
        ADAPTER.slice_with_cursor(
            &list([]),
            None,
            10,
            &CursorOrder::by_identity("remote-order").unwrap(),
        ),
        "InvalidArgumentException",
        "requires a field-based cursor order",
    );
}

#[test]
fn testCursorRejectsDuplicateTuplesWithoutUniqueTieBreaker() {
    let source = list([
        assoc(&[("id", Value::Int(1)), ("category", Value::from("same"))]),
        assoc(&[("id", Value::Int(2)), ("category", Value::from("same"))]),
    ]);

    assert_error(
        ADAPTER.slice_with_cursor(
            &source,
            None,
            10,
            &CursorOrder::by_fields(&["category"], "ASC").unwrap(),
        ),
        "InvalidArgumentException",
        "duplicate cursor tuples",
    );
}

#[test]
fn testSliceWithCursorEmptySource() {
    let result = cursor_slice(&list([]), None, 10, &default_order());

    assert_eq!(0, result.items.len());
    assert!(!result.has_next);
    assert!(result.next.is_none());
}
