//! Port of tests/Adapter/CursorValuesTraitTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Adapter/CursorValuesTraitTest.php

use php_value::Value;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Ulid, Uuid};
use symfony_ux_pagination::adapter::cursor_values::{compare_tuples, extract_cursor_values};

use crate::support::{TestObject, assert_error, assoc, date, std_class};

#[test]
fn testExtractFromObjectGetter() {
    let item = TestObject::default()
        .with_method("getId", Value::Int(42))
        .value();

    assert_eq!(
        vec![Value::Int(42)],
        extract_cursor_values(&item, &["id"]).unwrap()
    );
}

#[test]
fn testExtractFromObjectIsGetter() {
    let item = TestObject::default()
        .with_method("isActive", Value::Bool(true))
        .value();

    assert_eq!(
        vec![Value::Int(1)],
        extract_cursor_values(&item, &["active"]).unwrap()
    );
}

#[test]
fn testExtractFromPublicProperty() {
    let item = TestObject::default()
        .with_property("name", Value::from("Alice"))
        .value();

    assert_eq!(
        vec![Value::from("Alice")],
        extract_cursor_values(&item, &["name"]).unwrap()
    );
}

#[test]
fn testPrivatePropertyWithoutGetterIsReportedAsInaccessible() {
    // a private property is not among the public properties
    let item = TestObject::default().value();

    assert_error(
        extract_cursor_values(&item, &["name"]),
        "RuntimeException",
        "Cannot extract cursor field \"name\"",
    );
}

#[test]
fn testExtractFromArrayKey() {
    assert_eq!(
        vec![Value::Int(7), Value::from("b")],
        extract_cursor_values(
            &assoc(&[("id", Value::Int(7)), ("code", Value::from("b"))]),
            &["id", "code"]
        )
        .unwrap()
    );
}

#[test]
fn testExtractFromScalarWithIdField() {
    assert_eq!(
        vec![Value::Int(5)],
        extract_cursor_values(&Value::Int(5), &["id"]).unwrap()
    );
}

#[test]
fn testExtractNormalizesDateTime() {
    let item = assoc(&[("createdAt", date("2024-06-15 10:30:00"))]);

    assert_eq!(
        vec![Value::from("2024-06-15T10:30:00.000000Z")],
        extract_cursor_values(&item, &["createdAt"]).unwrap()
    );
}

#[test]
fn testExtractNormalizesDateTimeFromGetter() {
    let item = TestObject::default()
        .with_method("getCreatedAt", date("2023-01-02 03:04:05"))
        .value();

    assert_eq!(
        vec![Value::from("2023-01-02T03:04:05.000000Z")],
        extract_cursor_values(&item, &["createdAt"]).unwrap()
    );
}

#[test]
fn testExtractNormalizesUids() {
    let id = Uuid::from_string(b"0192e4a5-7b6c-7d8e-9f01-23456789abcd").unwrap();
    let reference = Ulid::from_string(b"01JB2AAYVC7Z4DMQ5W5DSJ1QGC").unwrap();

    assert_eq!(
        vec![
            Value::from("0192e4a5-7b6c-7d8e-9f01-23456789abcd"),
            Value::from("01JB2AAYVC7Z4DMQ5W5DSJ1QGC"),
        ],
        extract_cursor_values(
            &assoc(&[
                ("id", UidValue::value(Uid::Uuid(id))),
                ("reference", UidValue::value(Uid::Ulid(reference))),
            ]),
            &["id", "reference"]
        )
        .unwrap()
    );
}

#[test]
fn testExtractRejectsNull() {
    assert_error(
        extract_cursor_values(&assoc(&[("field", Value::Null)]), &["field"]),
        "RuntimeException",
        "must be non-null",
    );
}

#[test]
fn testExtractNormalizesBool() {
    assert_eq!(
        vec![Value::Int(1), Value::Int(0)],
        extract_cursor_values(
            &assoc(&[("a", Value::Bool(true)), ("b", Value::Bool(false))]),
            &["a", "b"]
        )
        .unwrap()
    );
}

#[test]
fn testExtractThrowsForMissingField() {
    assert_error(
        extract_cursor_values(&assoc(&[("id", Value::Int(1))]), &["missing"]),
        "RuntimeException",
        "Cannot extract cursor field \"missing\"",
    );
}

#[test]
fn testExtractThrowsForUnsupportedValueType() {
    assert_error(
        extract_cursor_values(&assoc(&[("field", std_class())]), &["field"]),
        "RuntimeException",
        "must be scalar, \\DateTimeInterface or a Symfony UID",
    );
}

/// `[$int, $string]`.
fn tuple(int: i64, string: &str) -> Vec<Value> {
    vec![Value::Int(int), Value::from(string)]
}

#[test]
fn testCompareTuplesEqual() {
    assert_eq!(0, compare_tuples(&tuple(1, "a"), &tuple(1, "a")));
}

#[test]
fn testCompareTuplesFirstFieldWins() {
    assert!(compare_tuples(&tuple(2, "a"), &tuple(1, "z")) > 0);
    assert!(compare_tuples(&tuple(1, "z"), &tuple(2, "a")) < 0);
}

#[test]
fn testCompareTuplesFallsBackToNextField() {
    assert!(compare_tuples(&tuple(1, "b"), &tuple(1, "a")) > 0);
    assert!(compare_tuples(&tuple(1, "a"), &tuple(1, "b")) < 0);
}

#[test]
fn testCompareTuplesWithDateStrings() {
    assert!(
        compare_tuples(
            &[Value::from("2024-01-01 00:00:00")],
            &[Value::from("2024-06-15 10:30:00")]
        ) < 0
    );
}
