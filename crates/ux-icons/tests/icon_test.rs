//! tests/Unit/IconTest.php: names and assertions are PHPUnit's; the data
//! providers' cases are `#[case]`s. `testSerialize` is n/a: `Icon` is
//! `Clone`, the port has no PHP serializer.
//!
//! Upstream: symfony/ux-icons tests/Unit/IconTest.php

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_ux_icons::icon::Icon;

use crate::{array, strings};

#[rstest]
fn testConstructor() {
    let icon = Icon::new("foo", strings(&[("foo", "bar")]));
    assert_eq!("foo", icon.inner_svg());
    assert_eq!(
        Some(&Value::from("bar")),
        icon.attributes().get(&"foo".into())
    );
}

/// `provideIdToName()`.
#[rstest]
#[case("foo", "foo")]
#[case("foo-bar", "foo-bar")]
#[case("foo-bar-baz", "foo-bar-baz")]
#[case("foo--bar", "foo:bar")]
#[case("foo--bar--baz", "foo:bar:baz")]
#[case("foo-bar--baz", "foo-bar:baz")]
#[case("foo--bar-baz", "foo:bar-baz")]
fn testIdToName(#[case] id: &str, #[case] name: &str) {
    assert_eq!(name, Icon::id_to_name(id).unwrap());
}

/// `provideNameToId()`.
#[rstest]
#[case("foo", "foo")]
#[case("foo-bar", "foo-bar")]
#[case("foo-bar-baz", "foo-bar-baz")]
#[case("foo:bar", "foo--bar")]
#[case("foo:bar:baz", "foo--bar--baz")]
#[case("foo-bar:baz", "foo-bar--baz")]
#[case("foo:bar-baz", "foo--bar-baz")]
fn testNameToId(#[case] name: &str, #[case] id: &str) {
    assert_eq!(id, Icon::name_to_id(name).unwrap());
}

/// `provideInvalidIds()`: `provideInvalidIdentifiers()` and its own.
#[rstest]
#[case("")]
#[case("FOO")]
#[case("&")]
#[case("é")]
#[case(".")]
#[case("/")]
#[case("foo-")]
#[case("-bar")]
#[case("_")]
#[case("foo_bar")]
#[case(" ")]
#[case("foo ")]
#[case(" foo")]
#[case("🙂")]
#[case("foo:")]
#[case(":foo")]
#[case("foo::bar")]
#[case("foo_bar--baz")]
#[case("foo--bar_baz")]
fn testIdToNameThrowsException(#[case] id: &str) {
    let error = Icon::id_to_name(id).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            format!("The id \"{id}\" is not a valid id.")
        ),
        (error.class(), error.message().to_owned())
    );
}

/// `provideInvalidNames()`: `provideInvalidIdentifiers()` and its own.
#[rstest]
#[case("")]
#[case("FOO")]
#[case("&")]
#[case("é")]
#[case(".")]
#[case("/")]
#[case("foo-")]
#[case("-bar")]
#[case("_")]
#[case("foo_bar")]
#[case(" ")]
#[case("foo ")]
#[case(" foo")]
#[case("🙂")]
#[case("foo:")]
#[case(":foo")]
#[case("foo::bar")]
#[case("foo:::bar")]
#[case("foo::")]
#[case("::foo")]
#[case("foo--bar")]
#[case("foo_bar:baz")]
#[case("foo:bar_baz")]
#[case("foo_bar:baz_qux")]
fn testNameToIdThrowsException(#[case] name: &str) {
    let error = Icon::name_to_id(name).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            format!("The name \"{name}\" is not a valid name.")
        ),
        (error.class(), error.message().to_owned())
    );
}

/// `provideValidIds()`: `provideValidIdentifiers()` and its own.
#[rstest]
#[case("foo")]
#[case("123")]
#[case("foo-bar")]
#[case("123-456")]
#[case("foo--bar")]
#[case("foo--bar-baz")]
#[case("foo-bar--baz")]
#[case("foo-bar--baz-qux")]
fn testIsValidIdWithValidIds(#[case] id: &str) {
    assert!(Icon::is_valid_id(id));
}

/// `provideInvalidIds()`.
#[rstest]
#[case("")]
#[case("FOO")]
#[case("&")]
#[case("é")]
#[case(".")]
#[case("/")]
#[case("foo-")]
#[case("-bar")]
#[case("_")]
#[case("foo_bar")]
#[case(" ")]
#[case("foo ")]
#[case(" foo")]
#[case("🙂")]
#[case("foo:")]
#[case(":foo")]
#[case("foo::bar")]
#[case("foo_bar--baz")]
#[case("foo--bar_baz")]
fn testIsValidIdWithInvalidIds(#[case] id: &str) {
    assert!(!Icon::is_valid_id(id));
}

/// `provideValidNames()`: `provideValidIdentifiers()` and its own.
#[rstest]
#[case("foo")]
#[case("123")]
#[case("foo-bar")]
#[case("123-456")]
#[case("foo:bar-baz")]
#[case("foo:bar")]
#[case("foo:bar:baz")]
#[case("foo-bar:baz-qux")]
fn testIsValidNameWithValidNames(#[case] name: &str) {
    assert!(Icon::is_valid_name(name));
}

/// `provideInvalidNames()`.
#[rstest]
#[case("")]
#[case("FOO")]
#[case("&")]
#[case("é")]
#[case(".")]
#[case("/")]
#[case("foo-")]
#[case("-bar")]
#[case("_")]
#[case("foo_bar")]
#[case(" ")]
#[case("foo ")]
#[case(" foo")]
#[case("🙂")]
#[case("foo:")]
#[case(":foo")]
#[case("foo::bar")]
#[case("foo:::bar")]
#[case("foo::")]
#[case("::foo")]
#[case("foo--bar")]
#[case("foo_bar:baz")]
#[case("foo:bar_baz")]
#[case("foo_bar:baz_qux")]
fn testIsValidNameWithInvalidNames(#[case] name: &str) {
    assert!(!Icon::is_valid_name(name));
}

/// `provideInvalidIds()`.
#[rstest]
#[case("")]
#[case("FOO")]
#[case("&")]
#[case("é")]
#[case(".")]
#[case("/")]
#[case("foo-")]
#[case("-bar")]
#[case("_")]
#[case("foo_bar")]
#[case(" ")]
#[case("foo ")]
#[case(" foo")]
#[case("🙂")]
#[case("foo:")]
#[case(":foo")]
#[case("foo::bar")]
#[case("foo_bar--baz")]
#[case("foo--bar_baz")]
fn testInvalidIdToName(#[case] id: &str) {
    assert!(!Icon::is_valid_id(id));
    let error = Icon::id_to_name(id).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            format!("The id \"{id}\" is not a valid id.")
        ),
        (error.class(), error.message().to_owned())
    );
}

/// `provideRenderAttributesTestCases()`.
#[rstest]
#[case::it_renders_empty_attributes(PhpArray::new(), "<svg>")]
#[case::it_renders_one_attribute(strings(&[("foo", "bar")]), "<svg foo=\"bar\">")]
#[case::it_renders_multiple_attributes(
    strings(&[("foo", "bar"), ("baz", "qux")]),
    "<svg foo=\"bar\" baz=\"qux\">"
)]
#[case::it_renders_true_attribute_with_no_value(
    array(vec![("foo", Value::Bool(true))]),
    "<svg foo>"
)]
#[case::it_does_not_render_attributes_with_false_value(
    array(vec![("foo", Value::Bool(false)), ("aria-foo", Value::Bool(false))]),
    "<svg>"
)]
#[case::it_converts_aria_attribute_with_true_value(
    array(vec![("aria-bar", Value::Bool(true))]),
    "<svg aria-bar=\"true\">"
)]
#[case::it_does_not_convert_aria_attribute_with_string_value(
    strings(&[("aria-foo", "0"), ("aria-bar", "true"), ("aria-baz", "false")]),
    "<svg aria-foo=\"0\" aria-bar=\"true\" aria-baz=\"false\">"
)]
fn testRenderAttributes(#[case] attributes: PhpArray, #[case] expected: &str) {
    let icon = Icon::new("", attributes);
    assert!(icon.to_html().starts_with(expected));
}

/// `provideWithAttributesTestCases()`.
#[rstest]
#[case::it_does_nothing_with_empty_attributes(
    strings(&[("foo", "bar")]),
    PhpArray::new(),
    strings(&[("foo", "bar")])
)]
#[case::it_does_nothing_with_same_attributes(
    strings(&[("foo", "bar")]),
    strings(&[("foo", "bar")]),
    strings(&[("foo", "bar")])
)]
#[case::it_does_nothing_with_same_attributes_incomplete(
    strings(&[("foo", "bar"), ("baz", "qux")]),
    strings(&[("foo", "bar")]),
    strings(&[("foo", "bar"), ("baz", "qux")])
)]
#[case::it_replaces_value_with_same_key(
    strings(&[("foo", "bar")]),
    strings(&[("foo", "foobar")]),
    strings(&[("foo", "foobar")])
)]
#[case::it_replaces_value_with_same_key_and_keep_others(
    strings(&[("foo", "bar"), ("baz", "qux")]),
    strings(&[("foo", "foobar")]),
    strings(&[("foo", "foobar"), ("baz", "qux")])
)]
fn testWithAttributes(
    #[case] attributes: PhpArray,
    #[case] with_attributes: PhpArray,
    #[case] expected: PhpArray,
) {
    let icon = Icon::new("foo", attributes);
    let icon = icon.with_attributes(&with_attributes).unwrap();
    assert_eq!(&expected, icon.attributes());
}
