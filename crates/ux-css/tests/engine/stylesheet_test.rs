//! Port of `Symfony\UX\Css\Tests\Engine\StylesheetTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/StylesheetTest.php

use php_value::{Value, php_array};
use rstest::rstest;
use symfony_ux_css::engine::breakpoints::Breakpoints;
use symfony_ux_css::engine::conditions::{ConditionSources, Conditions};
use symfony_ux_css::engine::css::{NodeKind, Root};
use symfony_ux_css::engine::js_value;
use symfony_ux_css::engine::style_decoder::StyleDecoder;
use symfony_ux_css::engine::style_encoder::StyleEncoder;
use symfony_ux_css::engine::stylesheet::Stylesheet;
use symfony_ux_css::engine::tokens::{Tokens, TokensOptions};
use symfony_ux_css::engine::utilities::{Transforms, Utilities};
use symfony_ux_css::exception::Error;

use crate::json;

fn breakpoints(widths: &str) -> Breakpoints {
    Breakpoints::new(&json(widths)).unwrap()
}

fn conditions(conditions: &str, widths: &str) -> Conditions {
    let sources = ConditionSources::default();
    Conditions::new(&json(conditions), breakpoints(widths), &sources).unwrap()
}

fn utilities(config: &str) -> Utilities {
    let transforms = Transforms::new();
    Utilities::new(&json(config), "_", Tokens::default(), transforms).unwrap()
}

/// Encodes, decodes and prints a style hash.
fn render(
    utilities: &Utilities,
    conditions: &Conditions,
    breakpoints: Option<&Breakpoints>,
    tokens: &Root,
    styles: &str,
) -> Result<String, Error> {
    let entries = StyleEncoder::new(utilities, conditions).encode(&json(styles))?;
    let styles = StyleDecoder::new(utilities, conditions, "").decode(&entries)?;
    Stylesheet::new(breakpoints).render(&styles, tokens, &Root::new())
}

/// A `hideFrom` style, with a transform that gives a `@breakpoint` rule.
fn hide_from(widths: &str, breakpoint: &str) -> Result<String, Error> {
    let mut transforms = Transforms::new();
    transforms.insert(
        "hideFrom".to_owned(),
        Box::new(|value, _| {
            let query = format!("@breakpoint {}", js_value::to_string(value)?);
            let styles = Value::from(php_array! { "display" => "none" });
            Ok(Some(php_array! { query => styles }))
        }),
    );
    let config = r#"{"hideFrom": {"className": "hide", "transform": {"__function": "transform"}}}"#;
    let utilities = Utilities::new(&json(config), "_", Tokens::default(), transforms)?;
    render(
        &utilities,
        &conditions("[]", widths),
        Some(&breakpoints(widths)),
        &Root::new(),
        &format!("{{\"hideFrom\": \"{breakpoint}\"}}"),
    )
}

#[test]
fn testBreakpointAtRulesBecomeMediaQueries() {
    assert_eq!(
        hide_from(r#"{"sm": "640px", "md": "768px"}"#, "md").unwrap(),
        "@layer utilities {\n  @media screen and (min-width: 48rem) {\n    .hide_md {\n      display: none;\n}\n}\n}"
    );
}

#[test]
fn testTheTokensLayerComesBeforeTheUtilitiesLayer() {
    let utilities = utilities(r#"{"color": {"className": "c"}}"#);
    let conditions = conditions("[]", "[]");
    let mut tokens = Root::new();
    let rule = tokens.create_in(Root::ROOT, NodeKind::rule(":where(html)"));
    tokens.create_in(rule, NodeKind::declaration("--colors-red", "#f00", false));
    let render = |styles| render(&utilities, &conditions, None, &tokens, styles).unwrap();
    assert_eq!(
        render(r#"{"color": "red"}"#),
        "@layer tokens {\n  :where(html) {\n    --colors-red: #f00;\n}\n}\n\n@layer utilities {\n  .c_red {\n    color: red;\n}\n}"
    );
    assert_eq!(
        render("[]"),
        "@layer tokens {\n  :where(html) {\n    --colors-red: #f00;\n}\n}"
    );
}

#[test]
fn testTokensAreResolvedInAtRules() {
    let tokens = Tokens::new(
        &json(r#"{"sizes": {"sm": {"value": "24rem"}}}"#),
        &json("[]"),
        &json("[]"),
        TokensOptions::default(),
    )
    .unwrap();
    let config = json(r#"{"color": {"className": "c"}}"#);
    let utilities = Utilities::new(&config, "_", tokens, Transforms::new()).unwrap();
    let css = render(
        &utilities,
        &conditions("[]", "[]"),
        None,
        &Root::new(),
        r#"{"@media (min-width: token(sizes.sm))": {"color": "red"}}"#,
    );
    assert_eq!(
        css.unwrap(),
        "@layer utilities {\n  @media (min-width: 24rem) {\n    .\\[\\@media_\\(min-width\\:_token\\(sizes\\.sm\\)\\)\\]\\:c_red {\n      color: red;\n}\n}\n}"
    );
}

#[test]
fn testUnknownBreakpointAtRuleIsRejected() {
    assert_eq!(
        hide_from(r#"{"sm": "640px"}"#, "xl"),
        Err(Error::InvalidArgument(
            "No \"xl\" breakpoint found.".to_owned()
        ))
    );
}

#[rstest]
#[case::nothing("[]", "")]
#[case::merged_selectors(
    r#"{"_hover":{"color":"red"},"_focus":{"color":"red"}}"#,
    "@layer utilities {\n\n  .focus\\:c_red:is(:focus, [data-focus]),.hover\\:c_red:is(:hover, [data-hover]) {\n    color: red;\n}\n}"
)]
#[case::merged_media_queries(
    r#"{"color":{"base":"red","md":"red"},"bg":{"md":"red"}}"#,
    "@layer utilities {\n  .c_red {\n    color: red;\n}\n\n  @media screen and (min-width: 48rem) {\n    .md\\:bg_red {\n      background: red;\n}\n    .md\\:c_red {\n      color: red;\n}\n}\n}"
)]
#[case::supports_before_media(
    r#"{"@supports (display: grid)":{"color":"red"},"bg":"blue","md":{"color":"green"}}"#,
    "@layer utilities {\n  .bg_blue {\n    background: blue;\n}\n\n  @supports (display: grid) {\n    .\\[\\@supports_\\(display\\:_grid\\)\\]\\:c_red {\n      color: red;\n}\n}\n\n  @media screen and (min-width: 48rem) {\n    .md\\:c_green {\n      color: green;\n}\n}\n}"
)]
#[case::conditions_sorted_by_pseudo_class(
    r#"{"color":"red","_hover":{"color":"blue","bg":"green"}}"#,
    "@layer utilities {\n  .c_red {\n    color: red;\n}\n\n  .hover\\:bg_green:is(:hover, [data-hover]) {\n    background: green;\n}\n\n  .hover\\:c_blue:is(:hover, [data-hover]) {\n    color: blue;\n}\n}"
)]
#[case::nested_at_rules(
    r#"{"@supports (display: grid)":{"md":{"color":"red"}}}"#,
    "@layer utilities {\n  @supports (display: grid) {\n    @media screen and (min-width: 48rem) {\n      .\\[\\@supports_\\(display\\:_grid\\)\\]\\:md\\:c_red {\n        color: red;\n}\n}\n}\n}"
)]
#[case::numbers_get_px(
    r#"{"width":42,"opacity":1,"zIndex":0}"#,
    "@layer utilities {\n  .op_1 {\n    opacity: 1;\n}\n\n  .z_0 {\n    z-index: 0;\n}\n\n  .w_42 {\n    width: 42px;\n}\n}"
)]
fn testRenderMatchesPanda(#[case] styles: &str, #[case] expected: &str) {
    let utilities = utilities(
        r#"{
            "color": {"className": "c"},
            "background": {"className": "bg", "shorthand": "bg"},
            "width": {"className": "w", "shorthand": "w"},
            "opacity": {"className": "op"},
            "zIndex": {"className": "z"}
        }"#,
    );
    let conditions = conditions(
        r#"{"hover": "&:is(:hover, [data-hover])", "focus": "&:is(:focus, [data-focus])"}"#,
        r#"{"sm": "640px", "md": "768px", "lg": "1024px"}"#,
    );
    let css = render(&utilities, &conditions, None, &Root::new(), styles);
    assert_eq!(css.unwrap(), expected);
}
