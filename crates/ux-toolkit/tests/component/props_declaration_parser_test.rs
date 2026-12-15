//! Upstream: symfony/ux-toolkit tests/Component/PropsDeclarationParserTest.php

use symfony_ux_toolkit::component::{PropsDeclaration, PropsDeclarationParser};

fn parse(source: &str) -> PropsDeclaration {
    PropsDeclarationParser::default().parse(source).unwrap()
}

fn default_of<'a>(declaration: &'a PropsDeclaration, name: &str) -> Option<&'a str> {
    declaration.get(name).unwrap().default.as_deref()
}

#[test]
fn testReturnsNullWhenNoPropsTag() {
    assert!(
        PropsDeclarationParser::default()
            .parse("<div>{{ foo }}</div>")
            .is_none()
    );
}

#[test]
fn testParsesNamesInDeclarationOrder() {
    assert_eq!(
        parse("{%- props id, open = false -%}").names(),
        ["id", "open"]
    );
}

#[test]
fn testRequiredPropIsFlaggedAsHavingNoDefault() {
    let declaration = parse("{%- props id, open = false -%}");

    assert!(!declaration.get("id").unwrap().has_default);
    assert!(declaration.get("open").unwrap().has_default);
}

#[test]
fn testBooleanNumberAndNullDefaultsRenderBare() {
    let declaration = parse("{%- props open = false, spacing = 2, name = null -%}");

    assert_eq!(default_of(&declaration, "open"), Some("false"));
    assert_eq!(default_of(&declaration, "spacing"), Some("2"));
    assert_eq!(default_of(&declaration, "name"), Some("null"));
}

#[test]
fn testStringDefaultsRenderSingleQuoted() {
    let declaration = parse("{%- props variant = 'default', label = \"Loading\", value = '' -%}");

    assert_eq!(default_of(&declaration, "variant"), Some("'default'"));
    assert_eq!(default_of(&declaration, "label"), Some("'Loading'"));
    assert_eq!(default_of(&declaration, "value"), Some("''"));
}

#[test]
fn testArrayDefaultRendersAsIs() {
    assert_eq!(
        default_of(&parse("{%- props choices = [] -%}"), "choices"),
        Some("[]")
    );
}

#[test]
fn testTopLevelCommaSplitIgnoresCommasInsideBracketsAndStrings() {
    let declaration = parse("{%- props items = ['x', 'y'], label = 'a, b', open = false -%}");

    assert_eq!(declaration.names(), ["items", "label", "open"]);
    assert_eq!(default_of(&declaration, "items"), Some("['x', 'y']"));
    assert_eq!(default_of(&declaration, "label"), Some("'a, b'"));
    assert_eq!(default_of(&declaration, "open"), Some("false"));
}

#[test]
fn testSupportsWhitespaceControlAndPlainTagForms() {
    let plain = parse("{% props asIcon = false %}");
    let trimmed = parse("{%- props asIcon = false -%}");

    assert_eq!(default_of(&plain, "asIcon"), Some("false"));
    assert_eq!(default_of(&trimmed, "asIcon"), Some("false"));
}

#[test]
fn testNonLiteralDefaultExpressionIsStillFlaggedAsHavingADefault() {
    let declaration = parse("{%- props label = foo ~ bar -%}");

    assert!(declaration.get("label").unwrap().has_default);
}

#[test]
fn testInlineDocCommentsAreIgnoredWhenParsingNamesAndDefaults() {
    let declaration = parse(
        "{%- props\n    ## string Unique identifier.\n    id,\n    ## 'default'|'line' The visual style variant.\n    variant = 'default'\n-%}",
    );

    assert_eq!(declaration.names(), ["id", "variant"]);
    assert!(!declaration.get("id").unwrap().has_default);
    assert_eq!(default_of(&declaration, "variant"), Some("'default'"));
}
