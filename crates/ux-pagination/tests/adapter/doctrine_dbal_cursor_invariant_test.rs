//! Port of tests/Adapter/DoctrineDbalCursorInvariantTest.php: cursor
//! stability invariants for the Doctrine DBAL adapter.
//!
//! Upstream: symfony/ux-pagination tests/Adapter/DoctrineDbalCursorInvariantTest.php

#![expect(
    clippy::disallowed_types,
    reason = "a source shares its connection (Arc), as PHP shares objects"
)]

use std::collections::HashSet;
use std::sync::Arc;

use php_value::Value;
use php_value::ops::to_int;
use php2rust_doctrine_dbal::Connection;
use rstest::{fixture, rstest};
use symfony_ux_pagination::adapter::{CursorAdapterInterface as _, DoctrineDbalAdapter};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorOrder};

use super::dbal_support::{connection, create_table, delete, execute, insert, source};
use crate::support::{assert_error, column, ints};

/// `setUp()`'s adapter.
const ADAPTER: DoctrineDbalAdapter = DoctrineDbalAdapter;

/// `setUp()`: the `items` table with 15 rows.
#[fixture]
fn db() -> Arc<Connection> {
    let connection = connection();
    create_table(
        &connection,
        "items",
        &[
            ("id", "integer", &[("autoincrement", Value::Bool(true))]),
            ("name", "string", &[("length", Value::Int(255))]),
        ],
    );
    for id in 1..=15 {
        insert(
            &connection,
            "items",
            &[("name", Value::from(format!("Item {id}").as_str()))],
        );
    }
    connection
}

/// `$this->ascendingIdOrder`.
fn ascending_id_order() -> CursorOrder {
    CursorOrder::by_fields(&["id"], "ASC").unwrap()
}

/// `query()`: `SELECT id, name FROM items`.
fn query(connection: &Arc<Connection>) -> Value {
    source(connection, |builder| {
        builder.select(&["id", "name"]).from("items", None);
    })
}

/// `array_column($page->items, 'id')` of a page.
fn page(
    connection: &Arc<Connection>,
    cursor: Option<&CursorBoundary>,
    limit: i64,
) -> (Vec<Value>, Option<CursorBoundary>, Option<CursorBoundary>) {
    let page = ADAPTER
        .slice_with_cursor(&query(connection), cursor, limit, &ascending_id_order())
        .unwrap();
    (column(&page.items, "id"), page.next, page.previous)
}

/// `range($from, $to)` as values.
fn ids(from: i64, to: i64) -> Vec<Value> {
    (from..=to).map(Value::Int).collect()
}

#[rstest]
fn testForwardWalkPartitionsDataset(db: Arc<Connection>) {
    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let (items, next, _) = page(&db, cursor.as_ref(), 4);
        seen.extend(items);
        cursor = next;
        if cursor.is_none() {
            break;
        }
    }

    assert_eq!(ids(1, 15), seen);
}

#[rstest]
fn testBackwardWalkIsExactInverseOfForwardWalk(db: Arc<Connection>) {
    let mut forward_pages = Vec::new();
    let mut cursor = None;
    let mut guard = 0;
    let mut last_previous;
    loop {
        let (items, next, previous) = page(&db, cursor.as_ref(), 4);
        forward_pages.push(items);
        cursor = next;
        last_previous = previous;
        guard += 1;
        if cursor.is_none() || guard >= 50 {
            break;
        }
    }

    assert_eq!(4, forward_pages.len());

    let mut backward_pages = Vec::new();
    let mut cursor = last_previous;
    let mut guard = 0;
    while let Some(boundary) = cursor.take() {
        guard += 1;
        if guard >= 50 {
            break;
        }
        let (items, _, previous) = page(&db, Some(&boundary), 4);
        backward_pages.push(items);
        cursor = previous;
    }

    backward_pages.reverse();
    assert_eq!(
        forward_pages[..forward_pages.len() - 1].to_vec(),
        backward_pages
    );
}

#[rstest]
fn testDeletionBetweenPagesDoesNotSkipSurvivingRows(db: Arc<Connection>) {
    let (first, next, _) = page(&db, None, 5);
    assert_eq!(ids(1, 5), first);

    delete(&db, "items", "id", Value::Int(3));
    delete(&db, "items", "id", Value::Int(7));

    let (second, _, _) = page(&db, next.as_ref(), 5);

    assert_eq!(ints(&[6, 8, 9, 10, 11]), second);
}

#[rstest]
fn testInsertionBetweenPagesDoesNotDuplicateRows(db: Arc<Connection>) {
    let (first, next, _) = page(&db, None, 5);
    insert(&db, "items", &[("name", Value::from("Inserted"))]);

    let mut seen = first;
    let mut cursor = next;
    while let Some(boundary) = cursor.take() {
        let (items, next, _) = page(&db, Some(&boundary), 5);
        seen.extend(items);
        cursor = next;
    }

    let unique: HashSet<i64> = seen.iter().map(to_int).collect();
    assert_eq!(seen.len(), unique.len());
    assert_eq!(ids(1, 16), seen);
}

#[rstest]
fn testNonTotalOrderIsRejected(db: Arc<Connection>) {
    execute(
        &db,
        "UPDATE items SET name = ?",
        vec![Value::from("duplicate")],
    );

    assert_error(
        ADAPTER.slice_with_cursor(
            &query(&db),
            None,
            5,
            &CursorOrder::by_fields(&["name"], "ASC").unwrap(),
        ),
        "InvalidArgumentException",
        "Cursor order is not total",
    );
}
