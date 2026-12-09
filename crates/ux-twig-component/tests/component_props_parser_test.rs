//! tests/Integration/Twig/ComponentPropsParserTest.php: names and
//! assertions are PHPUnit's. The kernel's environment tokenizes and
//! parses the templates at run time; a `PropsNode` is twig-rs's
//! extension node of the `PropsNode` class.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/Twig/ComponentPropsParserTest.php

use rstest::rstest;
use symfony_ux_twig_component::twig::props_node;
use twig::{Attr, Key, Node, NodeClass, Source};

use crate::kernel::twig;

/// `$node instanceof PropsNode`.
fn is_props_node(node: &Node) -> bool {
    node.is(NodeClass::ExtensionNode)
        && node.attr_bytes("class").as_deref() == Some(props_node::CLASS.as_bytes())
}

/// `$twig->parse($twig->tokenize(new Source($template, 'template')))`.
fn parse(template: &str) -> Node {
    let env = twig();
    env.parse(env.tokenize(Source::new(template, "template")).unwrap())
        .unwrap()
}

/// `findPropsNode($node)`.
fn find_props_node(node: &Node) -> Option<Node> {
    if is_props_node(node) {
        return Some(node.clone());
    }
    node.child_nodes().iter().find_map(find_props_node)
}

#[rstest]
#[case::one_prop_with_value("{% props propA=123 %} foo ", &[("propA", Some(123))], " foo ")]
#[case::one_prop_without_value("{% props propA %} foo ", &[("propA", None)], " foo ")]
#[case::no_props_with_values(
    "{% props propA, propB %} foo ",
    &[("propA", None), ("propB", None)],
    " foo "
)]
#[case::all_props_with_values(
    "{% props propA=1, propB=2 %} foo ",
    &[("propA", Some(1)), ("propB", Some(2))],
    " foo "
)]
#[case::some_props_with_values(
    "{% props propA, propB=2 %} foo ",
    &[("propA", None), ("propB", Some(2))],
    " foo "
)]
#[case::one_prop_with_value_and_trailing_comma(
    "{% props propA=123, %} foo ",
    &[("propA", Some(123))],
    " foo "
)]
#[case::one_prop_without_value_and_trailing_comma(
    "{% props propA, %} foo ",
    &[("propA", None)],
    " foo "
)]
#[case::no_props_with_values_and_trailing_comma(
    "{% props propA, propB, %} foo ",
    &[("propA", None), ("propB", None)],
    " foo "
)]
#[case::all_props_with_values_and_trailing_comma(
    "{% props propA=1, propB=2, %} foo ",
    &[("propA", Some(1)), ("propB", Some(2))],
    " foo "
)]
#[case::some_props_with_values_and_trailing_comma(
    "{% props propA, propB=2, %} foo ",
    &[("propA", None), ("propB", Some(2))],
    " foo "
)]
fn testPropsData(
    #[case] template: &str,
    #[case] props: &[(&str, Option<i64>)],
    #[case] text: &str,
) {
    let foo = parse(template);

    let body = foo.get_node("body").unwrap().get_node(0_i64).unwrap();
    assert!(body.has_node(0_i64));

    let props_node = body.get_node(0_i64).unwrap();
    assert!(is_props_node(&props_node));
    assert!(props_node.has_attr("names"));

    let Some(Attr::Array(names)) = props_node.attr("names") else {
        panic!("names is an array");
    };
    for (name, value) in props {
        assert!(
            names
                .iter()
                .any(|(_, n)| n.as_bytes() == Some(name.as_bytes()))
        );
        let key = Key::Str(name.as_bytes().to_vec());
        let Some(value) = value else {
            assert!(!props_node.has_node(key));
            continue;
        };
        assert!(props_node.has_node(key.clone()));
        let node = props_node.get_node(key).unwrap();
        assert!(node.has_attr("value"));
        assert_eq!(Some(*value), node.attr("value").and_then(|a| a.as_int()));
    }

    assert!(body.has_node(1_i64));
    let text_node = body.get_node(1_i64).unwrap();
    assert!(text_node.is(NodeClass::TextNode));
    assert!(text_node.has_attr("data"));
    assert_eq!(Some(text.as_bytes().to_vec()), text_node.attr_bytes("data"));
}

#[test]
fn testPropDocumentationIsCaptured() {
    let template = "{%- props\n    ## string Unique identifier.\n    id,\n    ## 'default'|'secondary' The visual style variant.\n    variant = 'default',\n    open = false\n-%}";

    let props_node = find_props_node(&parse(template)).unwrap();

    assert!(is_props_node(&props_node));
    assert_eq!(
        Some(b"string Unique identifier.".to_vec()),
        props_node::prop_documentation(&props_node, b"id")
    );
    assert_eq!(
        Some(b"'default'|'secondary' The visual style variant.".to_vec()),
        props_node::prop_documentation(&props_node, b"variant")
    );
    assert_eq!(None, props_node::prop_documentation(&props_node, b"open"));
}
