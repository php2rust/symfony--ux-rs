//! Port of `Symfony\UX\Css\Tests\Engine\UtilitiesTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/UtilitiesTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_css::engine::tokens::{Tokens, TokensOptions};
use symfony_ux_css::engine::utilities::{Transforms, Utilities};
use symfony_ux_css::exception::Error;

use crate::{assert_same, json};

fn utilities() -> Utilities {
    let config = json(
        r#"{
            "display": {"className": "d"},
            "background": {"className": "bg", "shorthand": "bg", "values": "colors"},
            "insetInlineEnd": {"className": "inset-e", "shorthand": ["insetEnd", "end"]},
            "srOnly": {"className": "sr", "transform": {"__function": "transform"}}
        }"#,
    );
    Utilities::new(&config, "_", Tokens::default(), Transforms::new()).unwrap()
}

#[test]
fn testShorthandsResolveToTheirProperty() {
    let utilities = utilities();
    assert_eq!(utilities.resolve_shorthand("bg"), "background");
    assert_eq!(utilities.resolve_shorthand("insetEnd"), "insetInlineEnd");
    assert_eq!(utilities.resolve_shorthand("end"), "insetInlineEnd");
    assert_eq!(utilities.resolve_shorthand("color"), "color");
}

#[test]
fn testClassNameComesFromTheUtility() {
    let utilities = utilities();
    assert_eq!(utilities.class_name("display"), "d");
    assert_eq!(utilities.class_name("bg"), "bg");
    assert_eq!(utilities.class_name("end"), "inset-e");
}

#[test]
fn testClassNameFallsBackToTheHyphenatedProperty() {
    assert_eq!(utilities().class_name("whiteSpace"), "white-space");
}

#[rstest]
#[case::token_category(
    "p",
    4,
    r#"{"className":"p_4","styles":{"padding":"var(--spacing-4)"}}"#
)]
#[case::negative_token(
    "p",
    "-4",
    r#"{"className":"p_-4","styles":{"padding":"calc(var(--spacing-4) * -1)"}}"#
)]
#[case::unknown_value("p", "10px", r#"{"className":"p_10px","styles":{"padding":"10px"}}"#)]
#[case::spaces_become_underscores(
    "p",
    "1px  2px",
    r#"{"className":"p_1px__2px","styles":{"padding":"1px  2px"}}"#
)]
#[case::reference(
    "p",
    "{spacing.4}",
    r#"{"className":"p_{spacing.4}","styles":{"padding":"var(--spacing-4)"}}"#
)]
#[case::arbitrary_value(
    "p",
    "[4]",
    r#"{"className":"p_[4]","styles":{"padding":"var(--spacing-4)"}}"#
)]
#[case::function_values(
    "margin",
    "auto",
    r#"{"className":"m_auto","styles":{"margin":"auto"}}"#
)]
#[case::function_values_with_a_token(
    "margin",
    "4",
    r#"{"className":"m_4","styles":{"margin":"var(--spacing-4)"}}"#
)]
#[case::object_values(
    "fontSmoothing",
    "subpixel-antialiased",
    r#"{"className":"font-smoothing_subpixel-antialiased","styles":{"fontSmoothing":"auto"}}"#
)]
#[case::color_mix("bg", "red.300/40", r#"{"className":"bg_red.300/40","styles":{"--mix-background":"color-mix(in srgb, var(--colors-red-300) 40%, transparent)","background":"var(--mix-background, var(--colors-red-300))"}}"#)]
#[case::color_token_without_mix(
    "bg",
    "red.300",
    r#"{"className":"bg_red.300","styles":{"background":"var(--colors-red-300)"}}"#
)]
#[case::custom_transform(
    "srOnly",
    true,
    r#"{"className":"sr_true","styles":{"position":"absolute"}}"#
)]
#[case::css_variable_resolves_tokens(
    "--size",
    "spacing.4",
    r#"{"className":"--size_spacing.4","styles":{"--size":"var(--spacing-4)"}}"#
)]
#[case::color_palette("colorPalette", "red", r#"{"className":"color-palette_red","styles":{"--colors-color-palette-300":"var(--colors-red-300)"}}"#)]
#[case::layer(
    "display",
    "flex",
    r#"{"className":"d_flex","styles":{"display":"flex"},"layer":"base"}"#
)]
fn testTransform(#[case] property: &str, #[case] value: impl Into<Value>, #[case] expected: &str) {
    let tokens = Tokens::new(
        &json(
            r##"{"spacing": {"4": {"value": "1rem"}}, "colors": {"red": {"300": {"value": "#f00"}}}}"##,
        ),
        &PhpArray::new(),
        &PhpArray::new(),
        TokensOptions::default(),
    )
    .unwrap();
    let config = json(
        r#"{
            "display": {"className": "d", "layer": "base"},
            "padding": {"className": "p", "shorthand": "p", "values": "spacing"},
            "margin": {
                "className": "m",
                "values": {
                    "__function": "values",
                    "probe": {"auto": "auto", "__category:spacing": "spacing"}
                }
            },
            "fontSmoothing": {
                "values": {"antialiased": "antialiased", "subpixel-antialiased": "auto"}
            },
            "background": {
                "className": "bg",
                "shorthand": "bg",
                "values": "colors",
                "transform": {"__function": "transform", "colorMix": "background"}
            },
            "srOnly": {
                "className": "sr",
                "values": {"type": "boolean"},
                "transform": {"__function": "transform"}
            }
        }"#,
    );
    let mut transforms = Transforms::new();
    transforms.insert(
        "srOnly".to_owned(),
        Box::new(|value, _| {
            let position = if value.is_truthy() {
                "absolute"
            } else {
                "static"
            };
            Ok(Some(php_array! { "position" => position }))
        }),
    );
    let utilities = Utilities::new(&config, "_", tokens, transforms).unwrap();

    let transformed = utilities.transform(property, &value.into()).unwrap();
    let mut actual = php_array! {
        "className" => transformed.class_name,
        "styles" => transformed.styles,
    };
    if let Some(layer) = transformed.layer {
        actual.insert("layer", layer.into());
    }
    assert_same(&actual, expected);
}

#[test]
fn testTransformWithoutImplementationIsUnsupported() {
    assert_eq!(
        utilities().transform("srOnly", &Value::Bool(true)),
        Err(Error::UnsupportedStyle(
            "The \"srOnly\" utility relies on a transform, which is not supported yet.".to_owned()
        ))
    );
}
