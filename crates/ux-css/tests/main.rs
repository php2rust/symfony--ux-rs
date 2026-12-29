//! The tests, built as one binary: each `tests/**/*.rs` file is a module;
//! the shared helpers are here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod css_class_list_test;
mod css_generator_test;
mod cva_test;
mod engine;
mod golden;
mod integration;
mod reference;
mod validation;

use std::fs;
use std::path::{Path, PathBuf};

use php_value::json::decode_assoc;
use php_value::{Key, PhpArray, PhpObject, Value};

/// `\stdClass`.
#[derive(Debug)]
struct StdClass;

impl PhpObject for StdClass {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `tests/fixtures`.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// `json_decode($json, true, flags: \JSON_THROW_ON_ERROR)`, which must give
/// an array.
fn json(text: &str) -> PhpArray {
    match decode_assoc(text.as_bytes(), 512, false).expect("the JSON is valid") {
        Value::Array(array) => array,
        value => panic!("not an array: {value:?}"),
    }
}

/// The JSON of a file of `tests/fixtures`.
fn json_file(path: &str) -> PhpArray {
    json(&fs::read_to_string(fixtures().join(path)).expect("the fixture exists"))
}

/// The array at a path of keys, empty when there is none.
fn at(array: &PhpArray, path: &[&str]) -> PhpArray {
    let mut array = array;
    for key in path {
        match array.get(&(*key).into()) {
            Some(Value::Array(nested)) => array = nested,
            _ => return PhpArray::new(),
        }
    }
    array.clone()
}

/// The text of a value.
fn text(value: &Value) -> &str {
    value
        .as_string()
        .and_then(|text| text.to_str())
        .expect("the value is UTF-8 text")
}

/// The text of a key.
fn key(key: &Key) -> String {
    String::from_utf8(key.bytes().into_owned()).expect("the key is UTF-8 text")
}

/// `assertSame()` of an array against its JSON text.
#[track_caller]
fn assert_same(actual: &PhpArray, expected: &str) {
    assert!(
        Value::Array(actual.clone()).identical(&Value::Array(json(expected))),
        "{actual:?}\nis not {expected}"
    );
}

/// `assertSame()` of a list of arrays against its JSON text.
#[track_caller]
fn assert_same_list(actual: impl IntoIterator<Item = PhpArray>, expected: &str) {
    assert_same(
        &PhpArray::list(actual.into_iter().map(Value::Array)),
        expected,
    );
}
