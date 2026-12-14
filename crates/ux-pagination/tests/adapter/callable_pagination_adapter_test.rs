//! Port of tests/Adapter/CallablePaginationAdapterTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Adapter/CallablePaginationAdapterTest.php

use php_value::Value;
use symfony_ux_pagination::adapter::{
    CallablePaginationAdapter, LookaheadAdapterInterface, OffsetAdapterInterface,
    PaginationAdapterInterface,
};
use symfony_ux_pagination::php::slice;

use crate::support::{assert_error, ints, list};

/// An adapter over `range(1, $count)`.
fn adapter_over(count: i64) -> CallablePaginationAdapter {
    let data: Vec<Value> = (1..=count).map(Value::Int).collect();
    CallablePaginationAdapter::new(
        move |offset, limit| Ok(list(slice(data.iter().cloned(), offset, limit))),
        move || Ok(Value::Int(count)),
    )
}

#[test]
fn testSupportsReturnsFalse() {
    let adapter = CallablePaginationAdapter::new(|_, _| Ok(list([])), || Ok(Value::Int(0)));

    // Callable adapter is never auto-discovered
    assert!(!adapter.supports(&Value::from("anything")));
}

#[test]
fn testSliceAndCount() {
    let adapter = adapter_over(50);

    assert_eq!(50, adapter.count(&Value::Null).unwrap());
    assert_eq!(
        ints(&[1, 2, 3, 4, 5]),
        adapter.slice(&Value::Null, 0, 5).unwrap()
    );
    assert_eq!(
        ints(&[11, 12, 13, 14, 15]),
        adapter.slice(&Value::Null, 10, 5).unwrap()
    );
}

#[test]
fn testSliceWithLookahead() {
    let adapter = adapter_over(25);

    let (items, has_more) = adapter.slice_with_lookahead(&Value::Null, 0, 10).unwrap();
    assert_eq!(10, items.len());
    assert!(has_more);

    let (items, has_more) = adapter.slice_with_lookahead(&Value::Null, 20, 10).unwrap();
    assert_eq!(5, items.len());
    assert!(!has_more);
}

#[test]
fn testSliceThrowsForNonArray() {
    let adapter = CallablePaginationAdapter::new(
        |_, _| Ok(Value::from("not an array")),
        || Ok(Value::Int(0)),
    );

    assert_error(adapter.slice(&Value::Null, 0, 10), "RuntimeException", "");
}

#[test]
fn testSliceWithLookaheadThrowsForNonArray() {
    let adapter = CallablePaginationAdapter::new(
        |_, _| Ok(Value::from("not an array")),
        || Ok(Value::Int(0)),
    );

    assert_error(
        adapter.slice_with_lookahead(&Value::Null, 0, 10),
        "RuntimeException",
        "Slicer callback must return an array",
    );
}

#[test]
fn testCountRejectsANonIntegerResult() {
    let adapter = CallablePaginationAdapter::new(|_, _| Ok(list([])), || Ok(Value::from("10")));

    assert_error(
        adapter.count(&Value::Null),
        "RuntimeException",
        "Counter callback must return a non-negative integer",
    );
}

#[test]
fn testCountRejectsANegativeResult() {
    let adapter = CallablePaginationAdapter::new(|_, _| Ok(list([])), || Ok(Value::Int(-1)));

    assert_error(
        adapter.count(&Value::Null),
        "RuntimeException",
        "Counter callback must return a non-negative integer",
    );
}
