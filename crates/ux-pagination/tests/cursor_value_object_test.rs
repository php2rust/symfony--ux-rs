//! Port of tests/CursorValueObjectTest.php.
//!
//! Upstream: symfony/ux-pagination tests/CursorValueObjectTest.php

use php_value::Value;
use symfony_ux_pagination::cursor::{CursorBoundary, CursorDirection, CursorOrder, CursorSlice};

use crate::support::{assert_error, assoc, ints};

#[test]
fn testBoundaryExposesItsValuesAndDirection() {
    let boundary = CursorBoundary::backward(vec![Value::Int(42), Value::from("release")]);

    assert_eq!(
        &[Value::Int(42), Value::from("release")][..],
        boundary.get_values()
    );
    assert!(!boundary.points_forward());
}

#[test]
fn testSliceExposesItemsAndBoundaries() {
    let next = CursorBoundary::new(ints(&[3]));
    let previous = CursorBoundary::backward(ints(&[1]));
    let items = vec![
        assoc(&[("id", Value::Int(1))]),
        assoc(&[("id", Value::Int(2))]),
    ];
    let slice = CursorSlice::new(
        items.clone(),
        Some(next.clone()),
        Some(previous.clone()),
        true,
    );

    assert_eq!(&items[..], slice.get_items());
    assert_eq!(Some(&next), slice.get_next_boundary());
    assert_eq!(Some(&previous), slice.get_previous_boundary());
    assert!(slice.has_next());
}

#[test]
fn testFieldOrderExposesNormalizedFieldsAndStableFingerprint() {
    let order = CursorOrder::by_fields(&["createdAt", "id"], "desc").unwrap();

    assert_eq!(
        Some(&["createdAt".to_owned(), "id".to_owned()][..]),
        order.get_fields()
    );
    assert_eq!(Some(CursorDirection::Desc), order.get_direction());
    assert_eq!(
        order.get_fingerprint(),
        CursorOrder::by_fields(&["createdAt", "id"], "DESC")
            .unwrap()
            .get_fingerprint()
    );
    assert_ne!(
        order.get_fingerprint(),
        CursorOrder::by_fields(&["id", "createdAt"], "DESC")
            .unwrap()
            .get_fingerprint()
    );
}

#[test]
fn testOpaqueOrderIdentityIsStableAndNotFieldBased() {
    let order = CursorOrder::by_identity("github:pull-requests:created-desc").unwrap();

    assert_eq!(None, order.get_fields());
    assert_eq!(None, order.get_direction());
    assert_eq!(
        order.get_fingerprint(),
        CursorOrder::by_identity("github:pull-requests:created-desc")
            .unwrap()
            .get_fingerprint()
    );
    assert_ne!(
        order.get_fingerprint(),
        CursorOrder::by_identity("github:pull-requests:updated-desc")
            .unwrap()
            .get_fingerprint()
    );
}

#[test]
fn testOrderRejectsInvalidDefinitions() {
    assert_error(
        CursorOrder::by_fields::<&str>(&[], "ASC"),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testOrderRejectsInvalidDirection() {
    assert_error(
        CursorOrder::by_fields(&["id"], "sideways"),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testOpaqueOrderRejectsEmptyIdentity() {
    assert_error(CursorOrder::by_identity(""), "InvalidArgumentException", "");
}
