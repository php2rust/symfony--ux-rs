//! Port of tests/CursorCodecTest.php.
//!
//! Upstream: symfony/ux-pagination tests/CursorCodecTest.php

use php_value::{Value, base64};
use symfony_ux_pagination::cursor::{CursorCodec, CursorCodecInterface, DecodedCursor};

use crate::support::{assert_error, ints, std_class};

/// `new CursorCodec($secret)`.
fn codec(secret: &str) -> CursorCodec {
    CursorCodec::new(secret).unwrap()
}

#[test]
fn testConstructorMarksTheSecretAsSensitive() {
    // #[\SensitiveParameter]: the secret never shows in a dump
    let dump = format!("{:?}", codec("application-secret"));

    assert!(!dump.contains("application-secret"));
}

#[test]
fn testEmptySecretIsRejected() {
    assert_error(
        CursorCodec::new(""),
        "Symfony\\UX\\Pagination\\Exception\\RuntimeException",
        "non-empty \"ux_pagination.cursor.secret\" or \"kernel.secret\"",
    );
}

#[test]
fn testSignedVersionedRoundTrip() {
    let codec = codec("application-secret");
    let values = vec![Value::Int(12), Value::from("2026-07-25")];
    let token = codec.encode(&values, true, "order-a", "products").unwrap();

    assert_eq!(
        DecodedCursor {
            values,
            forward: true,
        },
        codec.decode(&token, "order-a", "products").unwrap()
    );
}

#[test]
fn testTamperedTokenIsRejected() {
    let codec = codec("application-secret");
    let mut token = codec
        .encode(&ints(&[12]), true, "order-a", "products")
        .unwrap()
        .into_bytes();
    let at = token.len() - 2;
    token[at] = if token[at] == b'A' { b'B' } else { b'A' };
    let token = String::from_utf8(token).unwrap();

    assert_error(
        codec.decode(&token, "order-a", "products"),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testTokenCannotBeReusedForAnotherOrder() {
    let codec = codec("application-secret");
    let token = codec
        .encode(&ints(&[12]), true, "order-a", "products")
        .unwrap();

    assert_error(
        codec.decode(&token, "order-b", "products"),
        "InvalidArgumentException",
        "does not match this pagination order",
    );
}

#[test]
fn testTokenCannotBeVerifiedWithAnotherSecret() {
    let token = codec("first-secret")
        .encode(&ints(&[12]), true, "order-a", "products")
        .unwrap();

    assert_error(
        codec("second-secret").decode(&token, "order-a", "products"),
        "InvalidArgumentException",
        "signature",
    );
}

#[test]
fn testTokenCannotBeReusedForAnotherContext() {
    let codec = codec("application-secret");
    let token = codec
        .encode(&ints(&[12]), true, "order-a", "products")
        .unwrap();

    assert_error(
        codec.decode(&token, "order-a", "orders"),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testUnsignedLegacyTokenIsRejected() {
    let token = base64::encode(br#"{"v":[12]}"#);

    assert_error(
        codec("application-secret").decode(&token, "order-a", "products"),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testOversizedTokenIsRejectedBeforeDecoding() {
    assert_error(
        codec("secret").decode(&"a".repeat(4097), "order-a", "products"),
        "InvalidArgumentException",
        "",
    );
}

#[test]
fn testTooManyOrderedValuesAreRejectedBeforeEncoding() {
    let values: Vec<Value> = (1..=17).map(Value::Int).collect();

    assert_error(
        codec("secret").encode(&values, true, "order-a", "products"),
        "InvalidArgumentException",
        "at most 16 ordered values",
    );
}

#[test]
fn testNonScalarOrderedValueIsRejectedBeforeEncoding() {
    assert_error(
        codec("secret").encode(&[std_class()], true, "order-a", "products"),
        "InvalidArgumentException",
        "Invalid cursor value",
    );
}

#[test]
fn testNonFiniteFloatIsRejectedBeforeEncoding() {
    assert_error(
        codec("secret").encode(&[Value::Float(f64::NAN)], true, "order-a", "products"),
        "InvalidArgumentException",
        "must be finite",
    );
}

#[test]
fn testOutOfRangeFloatLiteralInTokenIsRejected() {
    let codec = codec("application-secret");
    let token = codec
        .encode(&[Value::Int(12)], true, "order-a", "products")
        .unwrap();
    let json = base64::decode(token.replace('-', "+").replace('_', "/").as_bytes());
    let json = String::from_utf8(json).unwrap();
    assert!(json.contains("\"values\":[12]"));
    let token = base64::encode(
        json.replace("\"values\":[12]", "\"values\":[1e999]")
            .as_bytes(),
    )
    .replace('+', "-")
    .replace('/', "_");

    assert_error(
        codec.decode(token.trim_end_matches('='), "order-a", "products"),
        "InvalidArgumentException",
        "Invalid cursor value.",
    );
}

#[test]
fn testInvalidBase64IsRejectedBeforeDecoding() {
    assert_error(
        codec("secret").decode("*", "order-a", "products"),
        "InvalidArgumentException",
        "Invalid cursor value",
    );
}

#[test]
fn testOversizedPayloadIsRejectedBeforeEncoding() {
    assert_error(
        codec("secret").encode(
            &[Value::from("a".repeat(4000).as_str())],
            true,
            "order-a",
            "products",
        ),
        "InvalidArgumentException",
        "too large to encode safely",
    );
}
