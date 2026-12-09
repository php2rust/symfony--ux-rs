//! tests/Integration/ComponentExtensionTest.php: names and assertions are
//! PHPUnit's. The templates are upstream's fixtures, rendered by the
//! test kernel (`kernel.rs`). The tests of class components and of
//! `createTemplate()` are not ported yet.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/ComponentExtensionTest.php

use php_value::{PhpArray, Value};
use rstest::rstest;

use crate::kernel::{render, render_with};

/// `[$key => $value, ...]` of strings.
fn strings(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, Value::from(*value));
    }
    array
}

/// `renderComponent($name, $data)`.
fn render_component(name: &str, data: &[(&str, &str)]) -> String {
    let mut context = PhpArray::new();
    context.insert("name", Value::from(name));
    context.insert("data", Value::Array(strings(data)));
    render_with("render_component.html.twig", context).unwrap()
}

#[test]
fn testCanNotRenderComponentWithInvalidExpressions() {
    assert!(render("invalid_flexible_component.html.twig").is_err());
}

#[test]
fn testRenderAnonymousComponent() {
    let output = render("anonymous_component.html.twig").unwrap();

    assert!(output.contains("Click me"));
    assert!(output.contains(r#"class="primary""#));
}

#[test]
fn testRenderAnonymousComponentOverwriteProps() {
    let output = render("anonymous_component_overwrite_props.html.twig").unwrap();

    assert!(output.contains("Click me"));
    assert!(output.contains(r#"class="secondary""#));
}

#[test]
fn testRenderAnonymousComponentInNestedDirectory() {
    let output = render("anonymous_component_nested_directory.html.twig").unwrap();

    assert!(output.contains("Submit"));
    assert!(output.contains(r#"class="primary""#));
}

#[test]
fn testComponentPropsOverwriteContextValue() {
    let output = render("anonymous_component_with_variable_already_in_context.html.twig").unwrap();

    assert!(output.contains("<p>foo</p>"));
}

#[test]
fn testComponentPropsOverwriteContextValueWithInputProp() {
    let output =
        render("anonymous_component_with_input_prop_with_same_name_in_context.html.twig").unwrap();

    assert!(output.contains("<p>bar</p>"));
}

#[test]
fn testComponentPropWithoutDefaultAcceptsNullValue() {
    let output = render("anonymous_component_with_null_props.html.twig").unwrap();

    assert!(output.contains("<p>required: NULL</p>"));
}

#[test]
fn testComponentPropWithoutDefaultAndWithoutValueThrows() {
    let e = render("anonymous_component_with_missing_required_prop.html.twig").unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\RuntimeError");
    assert!(String::from_utf8_lossy(e.message()).contains(
        r#"Prop "required" should be defined in "components/NullableProps.html.twig" at line 1."#
    ));
}

#[test]
fn testComponentPropWithDefaultKeepsNullValueExplicitlyPassed() {
    let output = render("anonymous_component_with_null_props.html.twig").unwrap();

    assert!(output.contains("<p>withDefault: NULL</p>"));
}

#[test]
fn testComponentPropWithDefaultIgnoresNullValueFromContext() {
    let output =
        render("anonymous_component_with_null_variable_already_in_context.html.twig").unwrap();

    assert!(output.contains("<p>withDefault: default</p>"));
}

#[test]
fn testComponentPropsWithTrailingComma() {
    let output = render("anonymous_component_props_trailing_comma.html.twig").unwrap();

    assert!(output.contains("Hello foo, bar, and foobar"));
    assert!(output.contains("Hello FOO, 123, and 456"));
}

#[rstest]
#[case::default_values(
    &[("class", "block")],
    "<div\n    foo=\"\"\n    bar=\"default\"\n    baz=\"default \"\n    qux=\" default\"\n     class=\"block\"\n/>"
)]
#[case::given_values(
    &[
        ("class", "block"),
        ("foo", "value"),
        ("bar", "value"),
        ("baz", "value"),
        ("qux", "value"),
    ],
    "<div\n    foo=\"value\"\n    bar=\"value\"\n    baz=\"default value\"\n    qux=\"value default\"\n     class=\"block\"\n/>"
)]
fn testRenderingAttributesManually(#[case] attributes: &[(&str, &str)], #[case] expected: &str) {
    let actual = render_component("RenderAttributes", attributes);

    assert_eq!(expected, actual.trim());
}

#[test]
fn testRenderingComponentWithNestedAttributes() {
    let output = render_component("NestedAttributes", &[]);

    assert_eq!(
        "<main>\n    <div>\n        <span>\n            <div/>\n\n        </span>\n    </div>\n</main>",
        output.trim()
    );

    let output = render_component(
        "NestedAttributes",
        &[
            ("class", "foo"),
            ("title:class", "bar"),
            ("title:span:class", "baz"),
        ],
    );

    assert_eq!(
        "<main class=\"foo\">\n    <div class=\"bar\">\n        <span class=\"baz\">\n            <div/>\n\n        </span>\n    </div>\n</main>",
        output.trim()
    );
}

#[test]
fn testComponentWithEmptyProps() {
    let output = render("anonymous_component_with_empty_props.html.twig").unwrap();

    assert!(output.contains("I have an empty props tag"));
}

#[rstest]
#[case::double_quote(r#""><script>alert("XSS")</script>"#)]
#[case::escaped_double_quote(r#"\"><script>alert(\"XSS\")</script>"#)]
#[case::single_quote(r#"'><script>alert("XSS")</script>"#)]
#[case::escaped_single_quote(r#"\'><script>alert("XSS")</script>"#)]
fn testHtmlSyntaxEscapesAttributeValues(#[case] input: &str) {
    let output = render_with(
        "anonymous_component_with_html_syntax.html.twig",
        strings(&[("input", input)]),
    )
    .unwrap();

    assert!(!output.contains("<script"));
    assert!(output.contains("&lt;scr"));
}

#[rstest]
#[case::double_quote(r#""><script>alert("XSS")</script>"#)]
#[case::escaped_double_quote(r#"\"><script>alert(\"XSS\")</script>"#)]
#[case::single_quote(r#"'><script>alert("XSS")</script>"#)]
#[case::escaped_single_quote(r#"\'><script>alert("XSS")</script>"#)]
fn testDynamicSyntaxEscapesAttributeValues(#[case] input: &str) {
    let output = render_with(
        "anonymous_component_with_dynamic_syntax.html.twig",
        strings(&[("input", input)]),
    )
    .unwrap();

    assert!(!output.contains("<script"));
    assert!(output.contains("&lt;scr"));
}

#[test]
fn testPropsAreRemovedFromAttributesInSingleCall() {
    let output = render_component(
        "PropsAndAttributesSeparation",
        &[
            ("propA", "valueA"),
            ("propB", "valueB"),
            ("propC", "valueC"),
            ("class", "my-class"),
            ("data-extra", "extra-value"),
        ],
    );

    // Props should be available as template variables
    assert!(output.contains("propA=valueA"));
    assert!(output.contains("propB=valueB"));
    assert!(output.contains("propC=valueC"));

    // Props should NOT be in attributes anymore
    assert!(output.contains("has-propA-attr=no"));
    assert!(output.contains("has-propB-attr=no"));
    assert!(output.contains("has-propC-attr=no"));

    // Non-prop attributes should still be in attributes
    assert!(output.contains("has-class-attr=yes"));
    assert!(output.contains("has-extra-attr=yes"));

    // Props should be defined in context
    assert!(output.contains("propA-in-context=yes"));
    assert!(output.contains("propB-in-context=yes"));
    assert!(output.contains("propC-in-context=yes"));

    // Non-prop attributes should be rendered in the div
    assert!(output.contains(r#"class="my-class""#));
    assert!(output.contains(r#"data-extra="extra-value""#));
}

#[test]
fn testExtraAttributesAreCleanedFromContext() {
    let output = render_component(
        "PropsAndAttributesSeparation",
        &[
            ("propA", "A"),
            ("propB", "B"),
            ("class", "test-class"),
            ("data-extra", "test-extra"),
            ("id", "test-id"),
        ],
    );

    // Props should be available
    assert!(output.contains("propA=A"));
    assert!(output.contains("propB=B"));
    assert!(output.contains("propC=default"));

    // All non-prop attributes should be in the attributes object
    assert!(output.contains(r#"class="test-class""#));
    assert!(output.contains(r#"data-extra="test-extra""#));
    assert!(output.contains(r#"id="test-id""#));
}

#[test]
fn testPropsWithDefaultValuesWhenNotProvided() {
    let output = render_component(
        "PropsAndAttributesSeparation",
        &[
            ("propA", "A"),
            ("propB", "B"),
            // propC is not provided, should use default
            ("class", "some-class"),
        ],
    );

    assert!(output.contains("propA=A"));
    assert!(output.contains("propB=B"));
    assert!(output.contains("propC=default"));

    // propC should not be in attributes
    assert!(output.contains("has-propC-attr=no"));
}

#[test]
fn testAttributesDoNotLeakToTemplateContext() {
    let output = render_component(
        "AttributesNotLeakingToContext",
        &[
            ("name", "test-name"),
            ("class", "my-class"),
            ("style", "color: red;"),
            ("data-foo", "bar"),
        ],
    );

    // The prop should be available
    assert!(output.contains("name=test-name"));

    // The attributes should be rendered in the HTML
    assert!(output.contains(r#"class="my-class""#));
    assert!(output.contains(r#"style="color: red;""#));
    assert!(output.contains(r#"data-foo="bar""#));

    // But the attribute names should NOT be defined as template variables
    assert!(output.contains("class-var-defined=no"));
    assert!(output.contains("style-var-defined=no"));
    assert!(output.contains("data_foo-var-defined=no"));
}
