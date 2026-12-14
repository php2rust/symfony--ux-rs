//! Port of tests/Adapter/ArrayCursorInvariantTest.php: walking all pages
//! partitions the dataset, backward navigation is the exact inverse of
//! forward navigation, and mutations between two page fetches never
//! skip or duplicate items.
//!
//! Upstream: symfony/ux-pagination tests/Adapter/ArrayCursorInvariantTest.php

use php_value::Value;
use symfony_ux_pagination::adapter::{ArrayPaginationAdapter, CursorAdapterInterface};
use symfony_ux_pagination::cursor::{CursorOrder, CursorSlice};

use crate::support::{assoc, column, field, ints, items_source, list};

/// `setUp()`: the adapter.
const ADAPTER: ArrayPaginationAdapter = ArrayPaginationAdapter::new();

/// `$this->ascendingIdOrder`.
fn ascending_id_order() -> CursorOrder {
    CursorOrder::by_fields(&["id"], "ASC").unwrap()
}

/// `walkForward($source, $perPage, $field, $direction)`.
fn walk_forward(
    source: &Value,
    per_page: i64,
    fields: &[&str],
    direction: &str,
) -> Vec<CursorSlice> {
    let mut pages = Vec::new();
    let mut cursor = None;
    let order = CursorOrder::by_fields(fields, direction).unwrap();
    for _guard in 0..50 {
        let page = ADAPTER
            .slice_with_cursor(source, cursor.as_ref(), per_page, &order)
            .unwrap();
        cursor.clone_from(&page.next);
        pages.push(page);
        if cursor.is_none() {
            break;
        }
    }
    pages
}

/// `collectIds($pages)`.
fn collect_ids(pages: &[CursorSlice]) -> Vec<Value> {
    pages
        .iter()
        .flat_map(|page| column(&page.items, "id"))
        .collect()
}

/// `range($from, $to)` as values (descending when `from > to`).
fn ids(from: i64, to: i64) -> Vec<Value> {
    if from <= to {
        (from..=to).map(Value::Int).collect()
    } else {
        (to..=from).rev().map(Value::Int).collect()
    }
}

#[test]
fn testForwardWalkPartitionsDatasetAsc() {
    let source = items_source(23);

    assert_eq!(
        ids(1, 23),
        collect_ids(&walk_forward(&source, 5, &["id"], "ASC"))
    );
}

#[test]
fn testForwardWalkPartitionsDatasetDesc() {
    let source = items_source(23);

    assert_eq!(
        ids(23, 1),
        collect_ids(&walk_forward(&source, 5, &["id"], "DESC"))
    );
}

#[test]
fn testForwardWalkPartitionsDatasetWithCompositeCursor() {
    // Non-unique first field: 23 items sharing only 3 distinct prices
    let items: Vec<(i64, f64)> = (1..=23)
        .map(|i| (i, f64::from(i32::try_from(i % 3).unwrap())))
        .collect();
    let source = list(
        items
            .iter()
            .map(|&(id, price)| assoc(&[("id", Value::Int(id)), ("price", Value::Float(price))])),
    );

    let pages = walk_forward(&source, 4, &["price", "id"], "ASC");
    let seen = collect_ids(&pages);

    assert_eq!(23, seen.len(), "Every item must be seen exactly once");
    let mut unique = seen.clone();
    unique.dedup();
    assert_eq!(23, unique.len(), "No item may be duplicated");

    // Display order must follow (price, id) lexicographically
    let mut expected = items;
    expected.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    expected.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    assert_eq!(
        expected
            .iter()
            .map(|&(id, _)| Value::Int(id))
            .collect::<Vec<_>>(),
        seen
    );
}

#[test]
fn testBackwardWalkIsExactInverseOfForwardWalk() {
    let source = items_source(23);

    let forward_pages = walk_forward(&source, 5, &["id"], "ASC");
    assert_eq!(5, forward_pages.len());

    // Walk backward from the last page using previousCursor only
    let mut backward_pages = Vec::new();
    let mut cursor = forward_pages[forward_pages.len() - 1].previous.clone();
    let mut guard = 0;
    while let Some(boundary) = &cursor {
        guard += 1;
        if guard >= 50 {
            break;
        }
        let page = ADAPTER
            .slice_with_cursor(&source, Some(boundary), 5, &ascending_id_order())
            .unwrap();
        cursor = page.previous.clone();
        backward_pages.push(page);
    }

    // Backward pages, reversed, must equal forward pages minus the last one
    let expected: Vec<Vec<Value>> = forward_pages[..forward_pages.len() - 1]
        .iter()
        .map(|page| column(&page.items, "id"))
        .collect();
    let actual: Vec<Vec<Value>> = backward_pages
        .iter()
        .rev()
        .map(|page| column(&page.items, "id"))
        .collect();

    assert_eq!(expected, actual);
}

#[test]
fn testDeletionBetweenPagesNeverSkipsSurvivors() {
    let source = items_source(15);

    let page1 = ADAPTER
        .slice_with_cursor(&source, None, 5, &ascending_id_order())
        .unwrap();
    assert_eq!(ids(1, 5), column(&page1.items, "id"));

    // Delete one already-seen item and one upcoming item
    let Value::Array(array) = &source else {
        unreachable!()
    };
    let mutated = list(
        array
            .values()
            .filter(|item| !matches!(field(item, "id"), Value::Int(3 | 7)))
            .cloned(),
    );

    let page2 = ADAPTER
        .slice_with_cursor(&mutated, page1.next.as_ref(), 5, &ascending_id_order())
        .unwrap();

    // Offset pagination would skip item 6 here; cursors must not
    assert_eq!(ints(&[6, 8, 9, 10, 11]), column(&page2.items, "id"));
}

#[test]
fn testInsertionBetweenPagesNeverDuplicates() {
    let source = items_source(15);

    let page1 = ADAPTER
        .slice_with_cursor(&source, None, 5, &ascending_id_order())
        .unwrap();

    // Insert one item before the cursor position and one after
    let Value::Array(array) = &source else {
        unreachable!()
    };
    let mutated = list(array.values().cloned().chain([
        assoc(&[("id", Value::Int(0)), ("name", Value::from("before"))]),
        assoc(&[("id", Value::Int(99)), ("name", Value::from("after"))]),
    ]));

    let mut seen = column(&page1.items, "id");
    let mut cursor = page1.next;
    let mut guard = 0;
    while let Some(boundary) = &cursor {
        guard += 1;
        if guard >= 50 {
            break;
        }
        let page = ADAPTER
            .slice_with_cursor(&mutated, Some(boundary), 5, &ascending_id_order())
            .unwrap();
        seen.extend(column(&page.items, "id"));
        cursor = page.next;
    }

    let mut unique = Vec::new();
    for id in &seen {
        if !unique.contains(id) {
            unique.push(id.clone());
        }
    }
    assert_eq!(unique, seen, "No item may appear twice across the walk");
    // Every original item after the first page, plus the appended one, is seen
    let mut wanted = ids(1, 15);
    wanted.push(Value::Int(99));
    assert_eq!(
        wanted.clone(),
        seen.into_iter()
            .filter(|id| wanted.contains(id))
            .collect::<Vec<_>>()
    );
}
