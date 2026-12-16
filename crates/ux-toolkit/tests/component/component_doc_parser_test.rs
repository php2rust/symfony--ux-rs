//! Upstream: symfony/ux-toolkit tests/Component/ComponentDocParserTest.php

use symfony_ux_toolkit::component::{ComponentDoc, ComponentDocParser};

fn parse(source: &str) -> ComponentDoc {
    ComponentDocParser::default().parse(source).unwrap()
}

#[test]
fn testParsesNameTypeAndDescription() {
    let doc = parse("{%- props\n    ## string Unique identifier.\n    id\n-%}");

    assert_eq!(doc.props.len(), 1);
    assert_eq!(doc.props[0].name, "id");
    assert_eq!(doc.props[0].r#type, "string");
    assert_eq!(doc.props[0].description, "Unique identifier.");
}

#[test]
fn testDefaultIsSourcedFromThePropsDeclaration() {
    let doc = parse("{%- props\n    ## boolean Whether it is open.\n    open = false\n-%}");

    assert_eq!(doc.props[0].description, "Whether it is open.");
    assert_eq!(doc.props[0].default.as_deref(), Some("false"));
}

#[test]
fn testStringDefaultFromPropsIsQuoted() {
    let doc = parse(
        "{%- props\n    ## 'default'|'line' The visual style variant.\n    variant = 'default'\n-%}",
    );

    assert_eq!(doc.props[0].r#type, "'default'|'line'");
    assert_eq!(doc.props[0].default.as_deref(), Some("'default'"));
}

#[test]
fn testMultiplePropsAreParsedInDeclarationOrder() {
    let doc = parse(
        "{%- props\n    ## string Unique identifier.\n    id,\n    ## 'default'|'line' The visual style variant.\n    variant = 'default',\n    ## boolean Whether it is open.\n    open = false\n-%}",
    );

    let names: Vec<_> = doc.props.iter().map(|p| p.name.as_str()).collect();
    let types: Vec<_> = doc.props.iter().map(|p| p.r#type.as_str()).collect();
    assert_eq!(names, ["id", "variant", "open"]);
    assert_eq!(types, ["string", "'default'|'line'", "boolean"]);
}

#[test]
fn testDescriptionKeepsInlineBackticksAndIsWhitespaceNormalized() {
    let doc = parse(
        "{%- props\n    ## array List of choices: `[{value: 'x'}]`   or grouped.\n    choices = []\n-%}",
    );

    assert_eq!(
        doc.props[0].description,
        "List of choices: `[{value: 'x'}]` or grouped."
    );
    assert_eq!(doc.props[0].default.as_deref(), Some("[]"));
}

#[test]
fn testParsesBlocks() {
    let doc = parse(
        "{%- props\n    ## string Unique identifier.\n    id\n-%}\n<div>\n    {## The dialog structure. #}\n    {%- block content %}{% endblock -%}\n</div>",
    );

    assert_eq!(doc.blocks.len(), 1);
    assert_eq!(doc.blocks[0].name, "content");
    assert_eq!(doc.blocks[0].description, "The dialog structure.");
}

#[test]
fn testReturnsEmptyDocWhenNoDocblocks() {
    let doc = parse("<div>Nothing here</div>");

    assert_eq!(doc.props, []);
    assert_eq!(doc.blocks, []);
}
