//! Port of `Symfony\UX\Css\Tests\Engine\StyleEncoderTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/StyleEncoderTest.php

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_ux_css::engine::breakpoints::Breakpoints;
use symfony_ux_css::engine::conditions::{ConditionSources, Conditions};
use symfony_ux_css::engine::style_encoder::StyleEncoder;
use symfony_ux_css::engine::style_entry::StyleEntry;
use symfony_ux_css::engine::tokens::Tokens;
use symfony_ux_css::engine::utilities::{Transforms, Utilities};
use symfony_ux_css::exception::Error;

use crate::{StdClass, assert_same, json};

/// `self::encoder()->encode($styles)`.
fn encode(styles: &str) -> Vec<StyleEntry> {
    try_encode(&json(styles)).unwrap()
}

/// `self::encoder()->encode($styles)`, which can throw.
fn try_encode(styles: &PhpArray) -> Result<Vec<StyleEntry>, Error> {
    let utilities = Utilities::new(
        &json(
            r#"{
                "width": {"className": "w", "shorthand": "w"},
                "background": {"className": "bg", "shorthand": "bg"},
                "marginLeft": {"className": "ml", "shorthand": "ml"}
            }"#,
        ),
        "_",
        Tokens::default(),
        Transforms::new(),
    )
    .unwrap();
    let conditions = Conditions::new(
        &json(
            r#"{
                "hover": "&:is(:hover, [data-hover])",
                "dark": ".dark &",
                "rtl": "[dir=rtl] &",
                "ltr": "[dir=ltr] &"
            }"#,
        ),
        Breakpoints::new(&json(r#"{"sm": "640px", "md": "768px", "lg": "1024px"}"#)).unwrap(),
        &ConditionSources::default(),
    )
    .unwrap();
    StyleEncoder::new(&utilities, &conditions).encode(styles)
}

#[rstest]
#[case::flat(
    r#"{"display":"flex","whiteSpace":"nowrap"}"#,
    r#"[["display","flex",[]],["whiteSpace","nowrap",[]]]"#
)]
#[case::shorthand_overrides_its_property(
    r#"{"width":"50px","w":"20px"}"#,
    r#"[["width","20px",[]]]"#
)]
#[case::conditional_value(
    r#"{"color":{"base":"red","md":"blue"}}"#,
    r#"[["color","red",[]],["color","blue",["md"]]]"#
)]
#[case::nested_conditions(
    r#"{"_hover":{"color":"red","_dark":{"bg":"blue"}}}"#,
    r#"[["color","red",["_hover"]],["background","blue",["_hover","_dark"]]]"#
)]
#[case::breakpoint_then_conditions(
    r#"{"top":{"sm":{"_rtl":"20px","_hover":"50px"},"lg":"120px"}}"#,
    r#"[["top","20px",["sm","_rtl"]],["top","50px",["sm","_hover"]],["top","120px",["lg"]]]"#
)]
#[case::conditions_then_breakpoint(
    r#"{"ml":{"_ltr":{"sm":"4"},"_rtl":"-4"}}"#,
    r#"[["marginLeft","4",["_ltr","sm"]],["marginLeft","-4",["_rtl"]]]"#
)]
#[case::responsive_array(
    r#"{"width":["50px",null,"60px"]}"#,
    r#"[["width","50px",[]],["width","60px",["md"]]]"#
)]
#[case::null_ignored(r#"{"color":null,"display":"flex"}"#, r#"[["display","flex",[]]]"#)]
#[case::url_ignored(
    r#"{"backgroundImage":"https://example.com/a.png","color":"red"}"#,
    r#"[["color","red",[]]]"#
)]
#[case::arbitrary_selector_and_nested_conditions(
    r#"{"& > p":{"color":"red"},"md":{"_hover":{"color":"blue"}}}"#,
    r#"[["color","red",["& > p"]],["color","blue",["md","_hover"]]]"#
)]
#[case::unknown_nesting_keeps_the_leaf_property(r#"{"foo":{"bar":"x"}}"#, r#"[["bar","x",[]]]"#)]
fn testEncodeMatchesPandaEncoder(#[case] styles: &str, #[case] expected: &str) {
    let encoded = encode(styles).into_iter().map(|entry| {
        let conditions = PhpArray::list(entry.conditions.into_iter().map(Value::from));
        Value::Array(PhpArray::list([
            entry.property.into(),
            entry.value.into(),
            conditions.into(),
        ]))
    });
    assert_same(&PhpArray::list(encoded), expected);
}

#[test]
fn testIdenticalEntriesAreKeptOnce() {
    let entries =
        encode(r#"{"color": {"base": "red", "_hover": "blue"}, "_hover": {"color": "blue"}}"#);
    assert_eq!(entries.len(), 2);
}

#[test]
fn testObjectsAreRejected() {
    let mut styles = PhpArray::new();
    styles.insert("display", Value::new_object(StdClass));
    assert!(matches!(
        try_encode(&styles),
        Err(Error::UnsupportedStyle(_))
    ));
}
