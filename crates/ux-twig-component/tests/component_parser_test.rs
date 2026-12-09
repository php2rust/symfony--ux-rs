//! tests/Integration/Twig/ComponentParserTest.php: names and assertions
//! are PHPUnit's. `createTemplate()` gives the templates `build.rs`
//! compiled (`tests/fixtures/create_template.json`); the test's empty
//! `ArrayLoader` does not matter, as no template is rendered.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/Twig/ComponentParserTest.php

use rstest::rstest;

use crate::kernel::create_template;

#[rstest]
#[case::Nope("Nope")]
#[case::NopeNope("NopeNope")]
#[case::Nope_Nope("Nope:Nope")]
#[case::Nope6("Nope6")]
fn testAcceptTwigComponentTagWithValidComponentName(#[case] name: &str) {
    let source = "{% component 'XXX' %}{% endcomponent %}".replace("XXX", name);

    assert!(create_template(&source, None).is_ok());
}

#[rstest]
#[case::Nope("Nope")]
#[case::NopeNope("NopeNope")]
#[case::Nope6("Nope6")]
fn testAcceptTwigComponentTagWithValidBareComponentName(#[case] name: &str) {
    let source = "{% component XXX %}{% endcomponent %}".replace("XXX", name);

    assert!(create_template(&source, None).is_ok());
}

#[rstest]
#[case::Nope("Nope")]
#[case::NopeNope("NopeNope")]
#[case::Nope_Nope("Nope:Nope")]
#[case::Nope6("Nope6")]
fn testAcceptHtmlComponentTagWithValidComponentName(#[case] name: &str) {
    let source = format!("<twig:{name}></twig:{name}>");

    assert!(create_template(&source, None).is_ok());
}

#[rstest]
#[case::Nope("Nope")]
#[case::NopeNope("NopeNope")]
#[case::Nope_Nope("Nope:Nope")]
#[case::Nope6("Nope6")]
fn testAcceptHtmlSelfClosingComponentTagWithValidComponentName(#[case] name: &str) {
    let source = format!("<twig:{name} />");

    assert!(create_template(&source, None).is_ok());
}

#[test]
fn testItThrowsWhenComponentNameCannotBeParsed() {
    let source = "{% component [] %}{% endcomponent %}";

    let e = create_template(source, Some("foo.html.twig")).unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\SyntaxError");
    let message = String::from_utf8_lossy(e.message()).into_owned();
    assert!(message.contains(r#"Could not parse component name in "foo.html.twig"#));
    assert!(message.contains(r#")" at line 1."#));
}

#[rstest]
#[case::array_index("(componentsArray[i])")]
#[case::object_property("(someObject.component)")]
#[case::component_name_variable("(componentNameVariable)")]
#[case::concatenation("(prefix ~ i)")]
fn testItAcceptsParenthesizedDynamicComponentExpression(#[case] expression: &str) {
    let source = format!("{{% component {expression} %}}{{% endcomponent %}}");

    assert!(create_template(&source, None).is_ok());
}

#[rstest]
#[case::array_index("componentsArray[i]")]
#[case::object_property("someObject.component")]
#[case::concatenation("prefix ~ i")]
fn testItRejectsUnparenthesizedDynamicComponentExpression(#[case] expression: &str) {
    let source = format!("{{% component {expression} %}}{{% endcomponent %}}");

    let e = create_template(&source, None).unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\SyntaxError");
    assert!(String::from_utf8_lossy(e.message()).contains(
        r#"When passing a dynamic component expression to "{% component %}", wrap the expression in parentheses, e.g. {% component (componentNameVariable) %}"#
    ));
}
