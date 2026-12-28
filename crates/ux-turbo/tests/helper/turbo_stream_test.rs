//! Upstream: symfony/ux-turbo tests/Helper/TurboStreamTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_turbo::helper::turbo_stream;

/// `TurboStream::$action($target, $html)`.
fn stream(action: &str, target: &str, html: &str) -> String {
    match action {
        "append" => turbo_stream::append(target, html),
        "prepend" => turbo_stream::prepend(target, html),
        "replace" => turbo_stream::replace(target, html, false),
        "update" => turbo_stream::update(target, html, false),
        "before" => turbo_stream::before(target, html),
        "after" => turbo_stream::after(target, html),
        _ => unreachable!("no such action"),
    }
}

#[rstest]
#[case::append("append")]
#[case::prepend("prepend")]
#[case::replace("replace")]
#[case::update("update")]
#[case::before("before")]
#[case::after("after")]
fn testStream(#[case] action: &str) {
    assert_eq!(
        format!(
            "<turbo-stream action=\"{action}\" targets=\"some[&quot;selector&quot;]\">\n    <template><div>content</div></template>\n</turbo-stream>"
        ),
        stream(action, "some[\"selector\"]", "<div>content</div>")
    );
}

#[rstest]
#[case::replace("replace")]
#[case::update("update")]
fn testStreamMorph(#[case] action: &str) {
    let html = if action == "replace" {
        turbo_stream::replace("some[\"selector\"]", "<div>content</div>", true)
    } else {
        turbo_stream::update("some[\"selector\"]", "<div>content</div>", true)
    };
    assert_eq!(
        format!(
            "<turbo-stream action=\"{action}\" targets=\"some[&quot;selector&quot;]\" method=\"morph\">\n    <template><div>content</div></template>\n</turbo-stream>"
        ),
        html
    );
}

#[test]
fn testRemove() {
    assert_eq!(
        "<turbo-stream action=\"remove\" targets=\"some[&quot;selector&quot;]\"></turbo-stream>",
        turbo_stream::remove("some[\"selector\"]")
    );
}

#[test]
fn testRefreshWithoutId() {
    assert_eq!(
        "<turbo-stream action=\"refresh\"></turbo-stream>",
        turbo_stream::refresh(None)
    );
}

#[test]
fn testRefreshWithId() {
    assert_eq!(
        "<turbo-stream action=\"refresh\" request-id=\"a&quot;b\"></turbo-stream>",
        turbo_stream::refresh(Some("a\"b"))
    );
}

#[test]
#[expect(clippy::approx_constant, reason = "the upstream test value")]
fn testCustom() {
    assert_eq!(
        "<turbo-stream action=\"customAction\" targets=\"some[&quot;selector&quot;]\" someAttr=\"someValue\" boolAttr intAttr=\"0\" floatAttr=\"3.14\">\n    <template><div>content</div></template>\n</turbo-stream>",
        turbo_stream::action(
            "customAction",
            "some[\"selector\"]",
            "<div>content</div>",
            &php_array![
                "someAttr" => "someValue",
                "boolAttr" => Value::Null,
                "intAttr" => 0,
                "floatAttr" => 3.14,
            ],
        )
        .unwrap()
    );
}

#[rstest]
#[case::action(php_array!["action" => "someAction"])]
#[case::targets(php_array!["targets" => "someTargets"])]
fn testCustomThrowsException(#[case] attr: PhpArray) {
    let error = turbo_stream::action(
        "customAction",
        "some[\"selector\"]",
        "<div>content</div>",
        &attr,
    )
    .unwrap_err();
    assert!(error.is_instance_of("InvalidArgumentException"));
}

#[test]
fn testCustomWithCommonAttributeNames() {
    let html = turbo_stream::action(
        "customAction",
        "some[\"selector\"]",
        "<div>content</div>",
        &php_array![
            "data-foo" => "a",
            "aria-hidden" => "true",
            "x:y" => "b",
            "@click" => "c",
            "a.b_c" => Value::Null,
        ],
    );

    assert_eq!(
        Ok("<turbo-stream action=\"customAction\" targets=\"some[&quot;selector&quot;]\" data-foo=\"a\" aria-hidden=\"true\" x:y=\"b\" @click=\"c\" a.b_c>\n    <template><div>content</div></template>\n</turbo-stream>".to_owned()),
        html
    );
}

#[rstest]
#[case::space_and_event_handler("foo onmouseover=alert(1)")]
#[case::equal_sign("a=b c")]
#[case::empty("")]
#[case::quote("a\"b")]
#[case::greater_than("a>b")]
#[case::slash("a/b")]
#[case::newline("a\nb")]
#[case::trailing_newline("ab\n")]
#[case::leading_digit("1a")]
#[case::leading_dash("-a")]
fn testCustomThrowsExceptionOnInvalidAttributeName(#[case] name: &str) {
    let error = turbo_stream::action(
        "customAction",
        "some[\"selector\"]",
        "<div>content</div>",
        &php_array![name => "value"],
    )
    .unwrap_err();

    assert!(error.is_instance_of("InvalidArgumentException"));
    assert!(
        error
            .message()
            .contains("is not a valid HTML attribute name"),
        "{error:?}"
    );
}
