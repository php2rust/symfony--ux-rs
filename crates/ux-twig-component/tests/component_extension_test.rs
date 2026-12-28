//! tests/Integration/ComponentExtensionTest.php: names and assertions are
//! PHPUnit's. The templates are upstream's fixtures, rendered by the
//! test kernel (`kernel.rs`), with the fixture components of
//! `fixture_components.rs`.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/ComponentExtensionTest.php

use php_value::object::StdClass;
use php_value::value::new_object;
use php_value::{PhpArray, PhpObject, Thrown, Value};
use rstest::rstest;

use crate::kernel::{component_runtime, render, render_template, render_with, twig};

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
    render_component_with(name, strings(data))
}

/// `renderComponent($name, $data)` with any data.
fn render_component_with(name: &str, data: PhpArray) -> String {
    let mut context = PhpArray::new();
    context.insert("name", Value::from(name));
    context.insert("data", Value::Array(data));
    render_with("render_component.html.twig", context).unwrap()
}

#[test]
fn testCanRenderComponent() {
    let output = render_component(
        "component_a",
        &[("propA", "prop a value"), ("propB", "prop b value")],
    );

    assert!(output.contains("propA: prop a value"));
    assert!(output.contains("propB: prop b value"));
    assert!(output.contains("service: service a value"));
}

#[test]
fn testCanRenderTheSameComponentMultipleTimes() {
    let output = render("multi_render.html.twig").unwrap();

    assert!(output.contains("propA: prop a value 1"));
    assert!(output.contains("propB: prop b value 1"));
    assert!(output.contains("propA: prop a value 2"));
    assert!(output.contains("propB: prop b value 2"));
    assert!(output.contains("b value: pre-mount b value 1"));
    assert!(output.contains("post value: value"));
    assert!(output.contains("service: service a value"));
}

#[test]
fn testCanRenderComponentWithMoreAdvancedTwigExpressions() {
    let output = render("flexible_component_attributes.html.twig").unwrap();

    assert!(output.contains("propA: A1"));
    assert!(output.contains("propB: B1"));
    assert!(output.contains("propA: A2"));
    assert!(output.contains("propB: B2"));
    assert!(output.contains("propA: A3"));
    assert!(output.contains("propB: B3"));
    assert!(output.contains("propA: A4"));
    assert!(output.contains("propB: B4"));
    assert!(output.contains("service: service a value"));
}

#[test]
fn testCanCustomizeTemplateWithAttribute() {
    let output = render_component("component_b", &[("value", "b value 1")]);

    assert!(output.contains("Custom template 1"));
}

#[test]
fn testCanCustomizeTemplateWithServiceTag() {
    let output = render_component("component_d", &[("value", "b value 1")]);

    assert!(output.contains("Custom template 2"));
}

#[test]
fn testCanRenderComponentWithAttributes() {
    let mut data = strings(&[
        ("prop", "prop value 1"),
        ("class", "bar"),
        ("style", "color:red;"),
        ("value", ""),
    ]);
    data.insert("autofocus", Value::Bool(true));
    let output = render_component_with("with_attributes", data);

    assert!(output.contains("Component Content (prop value 1)"));
    assert!(output.contains(
        r#"<button class="foo bar" type="button" style="color:red;" value="" autofocus="">"#
    ));

    let mut data = strings(&[("prop", "prop value 2")]);
    data.insert("attributes", Value::Array(strings(&[("class", "baz")])));
    data.insert("type", Value::from("submit"));
    data.insert("style", Value::from("color:red;"));
    let output = render_component_with("with_attributes", data);

    assert!(output.contains("Component Content (prop value 2)"));
    assert!(output.contains(r#"<button class="foo baz" type="submit" style="color:red;">"#));
}

#[test]
fn testCanSetCustomAttributesVariable() {
    let output = render_component("custom_attributes", &[("class", "from-custom")]);

    assert!(output.contains(r#"<div class="from-custom"></div>"#));
}

#[test]
fn testRenderComponentWithExposedVariables() {
    let output = render_component("with_exposed_variables", &[]);

    assert!(output.contains("Prop1: prop1 value"));
    assert!(output.contains("Prop2: prop2 value"));
    assert!(output.contains("Prop3: prop3 value"));
    assert!(output.contains("Method1: method1 value"));
    assert!(output.contains("Method2: method2 value"));
    assert!(output.contains("customMethod: customMethod value"));
}

#[test]
fn testCanUseComputedMethods() {
    let output = render_component("computed_component", &[]);

    assert!(output.contains("countDirect1: 1"));
    assert!(output.contains("countDirect2: 2"));
    assert!(output.contains("countComputed1: 3"));
    assert!(output.contains("countComputed2: 3"));
    assert!(output.contains("countComputed3: 3"));
    assert!(output.contains("propDirect: value"));
    assert!(output.contains("propComputed: value"));
}

#[test]
fn testCanDisableExposingPublicProps() {
    let output = render_component("no_public_props", &[]);

    assert!(output.contains("NoPublicProp1: default"));
}

#[test]
fn testCanRenderEmbeddedComponent() {
    let output = render("embedded_component.html.twig").unwrap();

    assert!(output.contains("<caption>data table</caption>"));
    assert!(output.contains("custom th (key)"));
    assert!(output.contains("custom td (1)"));
}

#[test]
fn testComponentWithNamespace() {
    let output = render_component("foo:bar:baz", &[]);

    assert!(output.contains("Content..."));
}

#[test]
fn testComponentClassPropertyWithDefaultKeepsNullValueExplicitlyPassed() {
    let output = render("class_component_with_null_props.html.twig").unwrap();

    assert!(output.contains("<p>property: NULL</p>"));
    assert!(output.contains("<p>mounted: NULL</p>"));
}

#[test]
fn testComponentClassPropertyWithDefaultKeepsItWhenPropIsNotPassed() {
    let output = render("class_component_with_omitted_props.html.twig").unwrap();

    assert!(output.contains("<p>property: default</p>"));
    assert!(output.contains("<p>mounted: default</p>"));
}

#[test]
fn testComponentWithConflictBetweenPropsFromTemplateAndClass() {
    let e = render("component_with_conflict_between_props_from_template_and_class.html.twig")
        .unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\RuntimeError");
    assert!(String::from_utf8_lossy(e.message()).contains(
        r#"Cannot define prop "name" in template "components/Conflict.html.twig". Property already defined in component class "Symfony\UX\TwigComponent\Tests\Fixtures\Component\Conflict""#
    ));
}

#[test]
fn testComponentWithConflictBetweenNullPropFromTemplateAndClass() {
    let e = render("component_with_conflict_between_null_prop_from_template_and_class.html.twig")
        .unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\RuntimeError");
    assert!(String::from_utf8_lossy(e.message()).contains(
        r#"Cannot define prop "name" in template "components/NullableConflict.html.twig". Property already defined in component class "Symfony\UX\TwigComponent\Tests\Fixtures\Component\NullableConflict""#
    ));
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

/// `[$key => [$values...]]`.
fn list(key: &str, values: &[&str]) -> PhpArray {
    let mut context = PhpArray::new();
    context.insert(
        key,
        Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v)))),
    );
    context
}

#[test]
fn testCanRenderEmbeddedComponentWithDynamicNameBuiltInLoop() {
    let output = render_template(
        r#"{% set prefix = "DynamicNameComponent" %}{% for i in 1..2 %}{% component (prefix ~ i) %}{% endcomponent %}{% endfor %}"#,
        PhpArray::new(),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
    assert!(output.contains("DynamicNameComponent2 rendered"));
}

#[test]
fn testThrowsWhenDynamicComponentNameDoesNotExist() {
    let e = render_template(
        r#"{% set prefix = "DynamicNameComponent" %}{% component (prefix ~ 3) %}{% endcomponent %}"#,
        PhpArray::new(),
    )
    .unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\RuntimeError");
    assert!(
        String::from_utf8_lossy(e.message())
            .contains(r#"Unknown component "DynamicNameComponent3"."#)
    );
}

#[rstest]
#[case::array_index(
    "{% for i in 0..1 %}{% component (componentsArray[i]) %}{% endcomponent %}{% endfor %}",
    list("componentsArray", &["DynamicNameComponent1", "DynamicNameComponent2"]),
    &["DynamicNameComponent1", "DynamicNameComponent2"]
)]
#[case::component_name_variable(
    "{% component (componentNameVariable) %}{% endcomponent %}",
    strings(&[("componentNameVariable", "DynamicNameComponent1")]),
    &["DynamicNameComponent1"]
)]
#[case::string_variable(
    "{% component (stringVariable) %}{% endcomponent %}",
    strings(&[("stringVariable", "DynamicNameComponent2")]),
    &["DynamicNameComponent2"]
)]
fn testCanRenderEmbeddedComponentFromExpression(
    #[case] template: &str,
    #[case] context: PhpArray,
    #[case] expected_components: &[&str],
) {
    let output = render_template(template, context).unwrap();

    for expected_component in expected_components {
        assert!(output.contains(&format!("{expected_component} rendered")));
    }
}

#[test]
fn testThrowsWhenStringVariableExpressionIsNotWrappedInParentheses() {
    let e = render_template(
        "{% component stringVariable %}{% endcomponent %}",
        strings(&[("stringVariable", "DynamicNameComponent2")]),
    )
    .unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\RuntimeError");
    assert!(String::from_utf8_lossy(e.message()).contains(r#"Unknown component "stringVariable""#));
}

#[test]
fn testBareComponentNameStaysStaticWhenSameNamedVariableExists() {
    let output = render_template(
        "{% component DynamicNameComponent1 %}{% endcomponent %}",
        strings(&[("DynamicNameComponent1", "DynamicNameComponent2")]),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
    assert!(!output.contains("DynamicNameComponent2 rendered"));
}

#[test]
fn testThrowsWhenExpressionDoesNotEvaluateToAComponentName() {
    let mut context = PhpArray::new();
    context.insert("obj", Value::Object(new_object(StdClass::default())));
    let e = render_template("{% component (obj) %}{% endcomponent %}", context).unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\SyntaxError");
    let message = String::from_utf8_lossy(e.message()).into_owned();
    assert!(message.contains("must evaluate to a component name (string/scalar/Stringable)"));
    assert!(message.contains("stdClass"));
}

#[test]
fn testCanRenderSelfClosingDynamicComponentWithStaticIs() {
    let output = render_template(
        r#"<twig:component is="DynamicNameComponent1" />"#,
        PhpArray::new(),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
}

#[test]
fn testCanRenderSelfClosingDynamicComponentWithDynamicIs() {
    let output = render_template(
        r#"<twig:component :is="componentName" />"#,
        strings(&[("componentName", "DynamicNameComponent1")]),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
}

#[test]
fn testCanRenderPairedDynamicComponentWithStaticIs() {
    let output = render_template(
        r#"<twig:component is="DynamicNameComponent1">content</twig:component>"#,
        PhpArray::new(),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
}

#[test]
fn testCanRenderPairedDynamicComponentWithDynamicIs() {
    let output = render_template(
        r#"<twig:component :is="componentName">content</twig:component>"#,
        strings(&[("componentName", "DynamicNameComponent1")]),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
}

#[test]
fn testCanRenderDynamicComponentWithDynamicIsInLoop() {
    let output = render_template(
        r#"{% set prefix = "DynamicNameComponent" %}{% for i in 1..2 %}<twig:component :is="prefix ~ i" />{% endfor %}"#,
        PhpArray::new(),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
    assert!(output.contains("DynamicNameComponent2 rendered"));
}

#[test]
fn testCanRenderDynamicComponentWithDynamicIsFromArray() {
    let output = render_template(
        r#"{% for i in 0..1 %}<twig:component :is="names[i]" />{% endfor %}"#,
        list("names", &["DynamicNameComponent1", "DynamicNameComponent2"]),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
    assert!(output.contains("DynamicNameComponent2 rendered"));
}

#[test]
fn testCanRenderDynamicComponentWithPropsViaStaticIs() {
    let output = render_template(
        r#"<twig:component is="component_a" propA="A" propB="B" />"#,
        PhpArray::new(),
    )
    .unwrap();

    assert!(output.contains("propA: A"));
    assert!(output.contains("propB: B"));
}

#[test]
fn testCanRenderDynamicComponentWithPropsViaDynamicIs() {
    let output = render_template(
        r#"<twig:component :is="name" propA="A" propB="B" />"#,
        strings(&[("name", "component_a")]),
    )
    .unwrap();

    assert!(output.contains("propA: A"));
    assert!(output.contains("propB: B"));
}

#[test]
fn testThrowsWhenDynamicComponentHtmlSyntaxNameDoesNotExist() {
    let e = render_template(
        r#"<twig:component :is="name" />"#,
        strings(&[("name", "NonExistent")]),
    )
    .unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\RuntimeError");
    assert!(String::from_utf8_lossy(e.message()).contains(r#"Unknown component "NonExistent""#));
}

#[test]
fn testCanRenderDynamicComponentInsideRegularComponent() {
    let output = render_template(
        r#"<twig:BasicComponent><twig:component :is="name" /></twig:BasicComponent>"#,
        strings(&[("name", "DynamicNameComponent1")]),
    )
    .unwrap();

    assert!(output.contains("DynamicNameComponent1 rendered"));
}

#[rstest]
// General
#[case::nested("x:men", false)]
#[case::nested_with_value(r#"x:men="u""#, false)]
#[case::dash("x-men", true)]
#[case::dash_with_value(r#"x-men="u""#, true)]
// AlpineJS
#[case::alpine_x_click(r#"x-click="count++""#, true)]
#[case::alpine_x_on_click(r#"x-on:click="count++""#, true)]
#[case::alpine_at_click(r#"@click="open""#, true)]
// Not AlpineJS
#[case::z_click(r#"z-click="count++""#, true)]
#[case::z_on_click(r#"z-on:click="count++""#, false)]
// Stencil
#[case::stencil_on_click(r#"onClick="count++""#, true)]
#[case::stencil_at_on_click(r#"@onClick="count++""#, true)]
// VueJs
#[case::vue_model(r#"v-model="message""#, true)]
#[case::vue_bind_id(r#"v-bind:id="dynamicId""#, true)]
#[case::vue_bind_id_no_value("v-bind:id", true)]
#[case::vue_submit_prevent(r#"@submit.prevent="onSubmit""#, true)]
// Not VueJs
#[case::z_model(r#"z-model="message""#, true)]
#[case::z_bind_id(r#"z-bind:id="dynamicId""#, false)]
#[case::z_bind_id_no_value("z-bind:id", false)]
fn testRenderPrefixedAttributes(#[case] attributes: &str, #[case] expect_contains: bool) {
    let output = render_template(
        &format!("<twig:PrefixedAttributes {attributes}/>"),
        PhpArray::new(),
    )
    .unwrap();

    assert_eq!(output.trim().contains(attributes), expect_contains);
}

#[test]
fn testRenderingHtmlSyntaxComponentWithNestedAttributes() {
    let output = render_template("<twig:NestedAttributes />", PhpArray::new()).unwrap();

    assert_eq!(
        "<main>\n    <div>\n        <span>\n            <div/>\n\n        </span>\n    </div>\n</main>",
        output.trim()
    );

    let output = render_template(
        r#"<twig:NestedAttributes class="foo" title:class="bar" title:span:class="baz" inner:class="foo" inner:@class="qux" @class="vex" />"#,
        PhpArray::new(),
    )
    .unwrap();

    assert_eq!(
        "<main class=\"foo\" @class=\"vex\">\n    <div class=\"bar\">\n        <span class=\"baz\">\n            <div class=\"foo\" @class=\"qux\"/>\n\n        </span>\n    </div>\n</main>",
        output.trim()
    );
}

/// `Symfony\UX\TwigComponent\Tests\Fixtures\User`: two private readonly
/// properties and their getters.
#[derive(Debug)]
struct User {
    name: &'static str,
    email: &'static str,
}

impl User {
    const CLASS: &'static str = "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\User";
}

impl PhpObject for User {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `(array) $user`: the private properties' mangled names.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0name", Self::CLASS).as_str(),
            Value::from(self.name),
        );
        properties.insert(
            format!("\0{}\0email", Self::CLASS).as_str(),
            Value::from(self.email),
        );
        properties
    }

    fn property(&self, _name: &[u8]) -> Option<Value> {
        None
    }

    fn methods(&self) -> Vec<String> {
        vec![
            "__construct".to_owned(),
            "getName".to_owned(),
            "getEmail".to_owned(),
        ]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getname" => Some(Ok(Value::from(self.name))),
            "getemail" => Some(Ok(Value::from(self.email))),
            _ => None,
        }
    }
}

#[test]
fn testRenderAnonymousComponentWithNonScalarProps() {
    let user = User {
        name: "Fabien",
        email: "test@test.com",
    };

    let mut context = PhpArray::new();
    context.insert("user", Value::Object(new_object(user)));
    let output = render_with("anonymous_component_none_scalar_prop.html.twig", context).unwrap();

    assert!(output.contains("class=\"foo\""));
    assert!(output.contains("Fabien"));
    assert!(output.contains("test@test.com"));
    assert!(output.contains("class variable defined? no"));
}

#[test]
fn testRenderComponentTagWithNullsafeProps() {
    let mut city = PhpArray::new();
    city.insert("organisation", Value::Null);

    let mut item = PhpArray::new();
    item.insert("city", StdClass::object(city));
    item.insert("title", Value::from("Title"));

    let mut context = PhpArray::new();
    context.insert("item", StdClass::object(item));
    let output = render_with("anonymous_component_nullsafe_props.html.twig", context).unwrap();

    assert_eq!(3, output.matches("- Title").count());
}

#[test]
fn testComponentWithPropsFromTemplateAndClass() {
    let output = render("component_with_props_from_template_and_class.html.twig").unwrap();

    assert!(output.contains("data-color='success'"));
    assert!(output.contains("data-size='lg'"));
    assert!(output.contains("Congrats !"));
}

#[test]
fn testDefaultsWithMergeableFilter() {
    let output = render("mergeable_tokens.html.twig").unwrap();

    // "data-foo" is not one of the special (class/data-controller/data-action) keys:
    // without the MergeableInterface routing the caller value would simply override the
    // default ("c"). Getting the merged "a b c" proves the protocol runs for any key,
    // across the full component render.
    assert!(output.contains("data-foo=\"a b c\""), "{output}");
}

#[test]
fn testHigherOrderComponentWithAttributeDefaults() {
    let output = render("higher_order_component.html.twig").unwrap();

    // Test base Modal component
    assert!(output.contains("<div class=\"modal\">"));
    assert!(output.contains("Simple modal content"));

    // Test Modal:Confirm adds confirmation buttons with default text and default class
    assert!(output.contains("Are you sure you want to delete this item?"));
    assert!(output.contains("<button type=\"button\" class=\"btn-secondary\">Cancel</button>"));
    assert!(output.contains("<button type=\"submit\" class=\"btn-primary\">Confirm</button>"));
    assert!(output.contains("<div class=\"modal modal-confirm\">"));

    // Test Modal:Confirm with custom button text
    assert!(output.contains("This action cannot be undone."));
    assert!(
        output.contains("<button type=\"button\" class=\"btn-secondary\">No, keep it</button>")
    );
    assert!(
        output.contains("<button type=\"submit\" class=\"btn-primary\">Yes, delete it</button>")
    );

    // Test Modal:Confirm passes attributes through to base Modal
    assert!(output.contains("data-controller=\"modal\""));
    assert!(output.contains("id=\"delete-modal\""));
    assert!(output.contains("Confirm deletion?"));
}

#[test]
fn testPropsWithHtmlAttrMergeFilter() {
    let output = render("html_attr_merge.html.twig").unwrap();

    assert!(output.contains("class=\"primary\""), "{output}");
    assert!(output.contains("data-action=\"click-&gt;dialog#open mouseenter-&gt;tooltip#show mouseleave-&gt;tooltip#hide focus-&gt;tooltip#show blur-&gt;tooltip#hide\""));
    // When no HTML Attr Type has been defined, the very last takes precedence
    assert!(output.contains("data-no-html-attr-type=\"trigger\""));
    assert!(output.contains("data-html-attr-type-cst=\"dialog, trigger\""));
}

#[test]
fn testDynamicAttributeShorthandPassesTheVariableWithTheSameName() {
    let output =
        render_template("<twig:TextField :value />", strings(&[("value", "Hello")])).unwrap();

    assert!(output.contains("value=\"Hello\""), "{output}");
}

#[test]
fn testCallerMergeableValueIsMergedIntoAPlainDefault() {
    let output = render("mergeable_caller.html.twig").unwrap();

    assert!(output.contains("data-foo=\"a b c\""), "{output}");
}

#[test]
fn testComponentIsRemovedFromTheStackWhenItsPreRenderFails() {
    let twig = twig();
    let mut context = strings(&[("name", "failing_exposed_variable")]);
    context.insert("data", Value::Array(PhpArray::new()));

    let e = twig
        .render(b"render_component.html.twig", context)
        .unwrap_err();

    assert_eq!("Twig\\Error\\RuntimeError", e.class());
    assert!(String::from_utf8_lossy(e.message()).contains("Cannot expose the value."));
    let runtime = component_runtime(&twig);
    let stack = runtime.renderer().component_stack();
    assert!(stack.current_component().unwrap().is_none());
}

#[test]
fn testEmbeddedComponentIsRemovedFromTheStackWhenItsPreRenderFails() {
    let twig = twig();
    let template = twig
        .create_template(
            b"{% component failing_exposed_variable %}{% endcomponent %}",
            None,
        )
        .unwrap();

    let e = template.render(&twig, PhpArray::new()).unwrap_err();

    assert_eq!("Twig\\Error\\RuntimeError", e.class());
    assert!(String::from_utf8_lossy(e.message()).contains("Cannot expose the value."));
    let runtime = component_runtime(&twig);
    let stack = runtime.renderer().component_stack();
    assert!(stack.current_component().unwrap().is_none());
}

#[test]
fn testComponentStackIsResetBetweenRequests() {
    let twig = twig();
    let props = strings(&[("propA", "a"), ("propB", "b")]);
    let mut context = strings(&[("name", "component_a")]);
    context.insert("data", Value::Array(props.clone()));
    twig.render(b"render_component.html.twig", context).unwrap();

    let runtime = component_runtime(&twig);
    let renderer = runtime.renderer();
    let stack = renderer.component_stack();
    stack
        .push(renderer.factory().create(b"component_a", props).unwrap())
        .unwrap();

    // the "kernel.reset" method of the renderer service
    renderer.reset().unwrap();

    assert!(stack.current_component().unwrap().is_none());
}
