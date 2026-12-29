//! Port of `Symfony\UX\Css\Tests\Engine\TokensTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/TokensTest.php

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_ux_css::engine::tokens::{Tokens, TokensOptions};
use symfony_ux_css::exception::Error;

use crate::{assert_same, json};

/// The `tokens` of `createTokens()`.
const TOKENS: &str = r##"{
    "colors": {
        "red": {"300": {"value": "#f00"}, "DEFAULT": {"value": "red"}},
        "fooBar": {"value": "blue"},
        "ghost": {"value": "{colors.red.300/50}"},
        "alias": {"value": "{colors.red.300}"}
    },
    "spacing": {
        "0": {"value": "0rem"},
        "4": {"value": "1rem"},
        "1.5": {"value": "0.375rem"},
        "px": {"value": "1px"}
    },
    "opacity": {"half": {"value": 0.5}, "seven": {"value": 0.07}},
    "fonts": {"sans": {"value": ["Inter", "sans-serif"]}},
    "easings": {"snappy": {"value": [0.4, 0, 0.2, 1]}},
    "shadows": {
        "sm": {"value": {"offsetX": 0, "offsetY": 1, "blur": 2, "spread": 0, "color": "black"}},
        "many": {"value": [
            "0 1px red",
            {"offsetX": 1, "offsetY": 2, "blur": 3, "spread": "4px", "color": "blue", "inset": true}
        ]}
    },
    "borders": {
        "thin": {"value": {"width": 1, "style": "solid", "color": "{colors.red.300}"}}
    },
    "gradients": {
        "sunset": {"value": {"type": "linear", "placement": "to right", "stops": ["red", "blue"]}},
        "stops": {"value": {
            "type": "radial",
            "placement": "circle",
            "stops": [{"color": "red", "position": 0}, {"color": "blue", "position": 100}]
        }}
    },
    "sizes": {"sm": {"value": "24rem"}},
    "assets": {"logo": {"value": {"type": "url", "value": "/logo.svg"}}},
    "empty": {"gone": {"value": ""}}
}"##;

/// The `semanticTokens` of `createTokens()`.
const SEMANTIC_TOKENS: &str = r#"{
    "colors": {
        "primary": {"value": {"base": "{colors.red.300}", "_dark": "{colors.fooBar}"}},
        "text": {"value": "{colors.red.300}"},
        "mixed": {"value": "{colors.red.300/half}"}
    },
    "spacing": {"gutter": {"value": {"base": "{spacing.4}", "lg": "{spacing.px}"}}}
}"#;

/// `self::createTokens()`.
fn create_tokens() -> Tokens {
    let options = TokensOptions {
        prefix: "pd".to_owned(),
        ..TokensOptions::default()
    };
    Tokens::new(
        &json(TOKENS),
        &json(SEMANTIC_TOKENS),
        &json(r#"{"sm": "640px", "md": "768px"}"#),
        options,
    )
    .unwrap()
}

/// Tokens without breakpoints and options.
fn tokens(tokens: &str, semantic_tokens: &str) -> Result<Tokens, Error> {
    Tokens::new(
        &json(tokens),
        &json(semantic_tokens),
        &PhpArray::new(),
        TokensOptions::default(),
    )
}

#[rstest]
#[case::nested_token("colors.red.300", Some("var(--pd-colors-red-300)"))]
#[case::default_is_dropped_from_the_name("colors.red", Some("var(--pd-colors-red)"))]
#[case::camel_case_becomes_dash_case("colors.fooBar", Some("var(--pd-colors-foo-bar)"))]
#[case::dots_are_escaped("spacing.1.5", Some(r"var(--pd-spacing-1\.5)"))]
#[case::semantic_token("colors.primary", Some("var(--pd-colors-primary)"))]
#[case::negative_spacing("spacing.-4", Some("calc(var(--pd-spacing-4) * -1)"))]
#[case::negative_semantic_spacing("spacing.-gutter", Some("calc(var(--pd-spacing-gutter) * -1)"))]
#[case::breakpoint("breakpoints.md", Some("var(--pd-breakpoints-md)"))]
#[case::breakpoint_size("sizes.breakpoint-sm", Some("var(--pd-sizes-breakpoint-sm)"))]
#[case::virtual_color_palette(
    "colors.colorPalette.300",
    Some("var(--pd-colors-color-palette-300)")
)]
#[case::no_negative_zero("spacing.-0", None)]
#[case::empty_token("empty.gone", None)]
#[case::unknown_token("colors.nope", None)]
fn testGetVar(#[case] name: &str, #[case] expected: Option<&str>) {
    assert_eq!(create_tokens().get_var(name), expected);
}

#[test]
fn testGetCategoryValues() {
    let tokens = create_tokens();
    let values = |category| -> Option<Vec<(String, String)>> {
        let values = tokens.category_values(category)?.clone();
        Some(values.into_iter().collect())
    };
    let expected = |pairs: &[(&str, &str)]| -> Option<Vec<(String, String)>> {
        let pairs = pairs.iter();
        Some(pairs.map(|(a, b)| ((*a).into(), (*b).into())).collect())
    };
    assert_eq!(
        values("spacing"),
        expected(&[
            ("0", "var(--pd-spacing-0)"),
            ("4", "var(--pd-spacing-4)"),
            ("1.5", r"var(--pd-spacing-1\.5)"),
            ("px", "var(--pd-spacing-px)"),
            ("gutter", "var(--pd-spacing-gutter)"),
            ("-4", "calc(var(--pd-spacing-4) * -1)"),
            ("-1.5", r"calc(var(--pd-spacing-1\.5) * -1)"),
            ("-px", "calc(var(--pd-spacing-px) * -1)"),
            ("-gutter", "calc(var(--pd-spacing-gutter) * -1)"),
        ])
    );
    assert_eq!(
        values("colors"),
        expected(&[
            ("red.300", "var(--pd-colors-red-300)"),
            ("red", "var(--pd-colors-red)"),
            ("fooBar", "var(--pd-colors-foo-bar)"),
            ("ghost", "var(--pd-colors-ghost)"),
            ("alias", "var(--pd-colors-alias)"),
            ("primary", "var(--pd-colors-primary)"),
            ("text", "var(--pd-colors-text)"),
            ("mixed", "var(--pd-colors-mixed)"),
            ("colorPalette.300", "var(--pd-colors-color-palette-300)"),
            ("colorPalette", "var(--pd-colors-color-palette)"),
        ])
    );
    assert_eq!(values("nope"), None);
}

#[test]
fn testGetCategories() {
    let tokens = create_tokens();
    let categories: Vec<&str> = tokens.categories().collect();
    for category in ["colors", "spacing", "opacity"] {
        assert!(categories.contains(&category));
    }
    assert!(!categories.contains(&"nope"));
}

#[rstest]
#[case::plain_value("colors.red.300", Value::from("#f00"))]
#[case::number("opacity.half", Value::from(0.5))]
#[case::font_list("fonts.sans", Value::from("Inter, sans-serif"))]
#[case::easing_list("easings.snappy", Value::from("cubic-bezier(0.4, 0, 0.2, 1)"))]
#[case::composite_shadow("shadows.sm", Value::from("0px 1px 2px 0px black"))]
#[case::shadow_list("shadows.many", Value::from("0 1px red, inset  1px 2px 3px 4px blue"))]
#[case::composite_border_with_a_reference(
    "borders.thin",
    Value::from("1px solid var(--pd-colors-red-300)")
)]
#[case::gradient(
    "gradients.sunset",
    Value::from("linear-gradient(to right, red, blue)")
)]
#[case::gradient_with_positions(
    "gradients.stops",
    Value::from("radial-gradient(circle, red 0px, blue 100px)")
)]
#[case::url_asset("assets.logo", Value::from(r#"url("/logo.svg")"#))]
#[case::color_mixed_in_a_token(
    "colors.ghost",
    Value::from("color-mix(in srgb, var(--pd-colors-red-300) 50%, transparent)")
)]
#[case::reference("colors.alias", Value::from("var(--pd-colors-red-300)"))]
#[case::semantic_token_keeps_its_last_condition(
    "colors.primary",
    Value::from("var(--pd-colors-foo-bar)")
)]
#[case::semantic_token_with_one_value("colors.text", Value::from("var(--pd-colors-red-300)"))]
#[case::semantic_color_mix(
    "colors.mixed",
    Value::from("color-mix(in srgb, var(--pd-colors-red-300) 50%, transparent)")
)]
#[case::negative_spacing("spacing.-px", Value::from("calc(var(--pd-spacing-px) * -1)"))]
#[case::virtual_token("colors.colorPalette.300", Value::from("colors.colorPalette.300"))]
#[case::empty_token("empty.gone", Value::from(""))]
#[case::unknown_token("colors.nope", Value::Null)]
fn testGetValue(#[case] name: &str, #[case] expected: Value) {
    let tokens = create_tokens();
    let actual = tokens.get_value(name).unwrap_or(&Value::Null);
    assert!(actual.identical(&expected), "{actual:?}");
}

#[rstest]
#[case::plain_value("colors.red.300", Some("#f00"))]
#[case::reference("colors.alias", Some("#f00"))]
#[case::semantic_token("colors.text", Some("#f00"))]
#[case::conditional_semantic_token_gives_its_base_value("colors.primary", Some("#f00"))]
#[case::conditional_spacing_gives_its_base_value("spacing.gutter", Some("1rem"))]
#[case::reference_inside_a_value("colors.ghost", Some("color-mix(in srgb, #f00 50%, transparent)"))]
#[case::negative_spacing("spacing.-4", Some("-1rem"))]
#[case::negative_semantic_spacing("spacing.-gutter", Some("-1rem"))]
#[case::number("opacity.half", Some("0.5"))]
#[case::virtual_color_palette("colors.colorPalette.300", None)]
#[case::unknown_token("colors.nope", None)]
fn testGetResolvedValue(#[case] name: &str, #[case] expected: Option<&str>) {
    let value = create_tokens().get_resolved_value(name).unwrap();
    assert_eq!(value.as_deref(), expected);
}

#[rstest]
#[case::panda_example(r#"<svg xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 16 16"><path stroke="white" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 8h8"/></svg>"#, r#"url("data:image/svg+xml,%3csvg xmlns='http://www.w3.org/2000/svg' fill='none' viewBox='0 0 16 16'%3e%3cpath stroke='white' stroke-linecap='round' stroke-linejoin='round' stroke-width='2' d='M4 8h8'/%3e%3c/svg%3e")"#)]
#[case::byte_order_mark_whitespace_and_color_names("\u{feff}<svg fill=\"#FF0000\" stroke=\"#fff\">\n  <path d=\"M0 0\"/>  </svg>", r#"url("data:image/svg+xml,%3csvg fill='red' stroke='white'%3e %3cpath d='M0 0'/%3e %3c/svg%3e")"#)]
#[case::characters_left_as_is_by_encodeuricomponent(r##"<svg><text>héllo (1) & *ok* ~!</text><rect fill="#000000ff" stroke="#0fff0"/></svg>"##, r#"url("data:image/svg+xml,%3csvg%3e%3ctext%3eh%c3%a9llo (1) %26 *ok* ~!%3c/text%3e%3crect fill='black' stroke='%230fff0'/%3e%3c/svg%3e")"#)]
#[case::first_matching_color_name(
    r##"<svg fill="#00ffff" a="#0f0" b="#ffffff1"/>"##,
    r#"url("data:image/svg+xml,%3csvg fill='aqua' a='lime' b='%23ffffff1'/%3e")"#
)]
fn testSvgAssetsBecomeDataUris(#[case] svg: &str, #[case] expected: &str) {
    let mut asset = json(r#"{"type": "svg"}"#);
    asset.insert("value", svg.into());
    let mut icon = PhpArray::new();
    icon.insert("value", asset.into());
    let mut assets = PhpArray::new();
    assets.insert("icon", icon.into());
    let mut config = PhpArray::new();
    config.insert("assets", assets.into());
    let empty = PhpArray::new();
    let tokens = Tokens::new(&config, &empty, &empty, TokensOptions::default()).unwrap();
    assert_eq!(
        tokens.get_value("assets.icon"),
        Some(&Value::from(expected))
    );
}

#[test]
fn testGetVars() {
    let tokens = create_tokens();
    let vars = tokens.vars();
    let conditions: Vec<&String> = vars.keys().collect();
    assert_eq!(conditions, ["base", "_dark", "lg"]);
    assert_same(
        &vars["_dark"],
        r#"{"--pd-colors-primary": "var(--pd-colors-foo-bar)"}"#,
    );
    assert_same(
        &vars["lg"],
        r#"{"--pd-spacing-gutter": "var(--pd-spacing-px)"}"#,
    );
    assert_same(
        &vars["base"],
        r##"{
            "--pd-colors-red-300": "#f00",
            "--pd-colors-red": "red",
            "--pd-colors-foo-bar": "blue",
            "--pd-colors-ghost": "color-mix(in srgb, var(--pd-colors-red-300) 50%, transparent)",
            "--pd-colors-alias": "var(--pd-colors-red-300)",
            "--pd-spacing-0": "0rem",
            "--pd-spacing-4": "1rem",
            "--pd-spacing-1\\.5": "0.375rem",
            "--pd-spacing-px": "1px",
            "--pd-opacity-half": 0.5,
            "--pd-opacity-seven": 0.07,
            "--pd-fonts-sans": "Inter, sans-serif",
            "--pd-easings-snappy": "cubic-bezier(0.4, 0, 0.2, 1)",
            "--pd-shadows-sm": "0px 1px 2px 0px black",
            "--pd-shadows-many": "0 1px red, inset  1px 2px 3px 4px blue",
            "--pd-borders-thin": "1px solid var(--pd-colors-red-300)",
            "--pd-gradients-sunset": "linear-gradient(to right, red, blue)",
            "--pd-gradients-stops": "radial-gradient(circle, red 0px, blue 100px)",
            "--pd-sizes-sm": "24rem",
            "--pd-sizes-breakpoint-sm": "640px",
            "--pd-sizes-breakpoint-md": "768px",
            "--pd-assets-logo": "url(\"/logo.svg\")",
            "--pd-breakpoints-sm": "640px",
            "--pd-breakpoints-md": "768px",
            "--pd-colors-primary": "var(--pd-colors-red-300)",
            "--pd-colors-text": "var(--pd-colors-red-300)",
            "--pd-colors-mixed": "color-mix(in srgb, var(--pd-colors-red-300) 50%, transparent)",
            "--pd-spacing-gutter": "var(--pd-spacing-4)"
        }"##,
    );
}

#[test]
fn testConditionsOfAColorMixedSemanticTokenAreKept() {
    let tokens = tokens(
        r##"{"colors": {"red": {"value": "#f00"}, "blue": {"value": "#00f"}}}"##,
        r#"{"colors": {"overlay": {"value": {"base": "{colors.red/50}", "_dark": "{colors.blue}"}}}}"#,
    )
    .unwrap();
    assert_same(
        &tokens.vars()["_dark"],
        r#"{"--colors-overlay": "var(--colors-blue)"}"#,
    );
}

#[test]
fn testHas() {
    let tokens = create_tokens();
    assert!(tokens.has("breakpoints.sm"));
    assert!(tokens.has("empty.gone"));
    assert!(!tokens.has("breakpoints.xl"));
}

#[test]
fn testGetColorPalette() {
    let tokens = create_tokens();
    assert_same(
        tokens.color_palette("red").unwrap(),
        r#"{
            "--pd-colors-color-palette-300": "var(--pd-colors-red-300)",
            "--pd-colors-color-palette": "var(--pd-colors-red)"
        }"#,
    );
    assert_same(
        tokens.color_palette("fooBar").unwrap(),
        r#"{"--pd-colors-color-palette": "var(--pd-colors-foo-bar)"}"#,
    );
    assert_eq!(
        tokens.color_palette_names(),
        [
            "red", "fooBar", "ghost", "alias", "primary", "text", "mixed"
        ]
    );
    assert!(tokens.color_palette("nope").is_none());
}

#[rstest]
#[case::curly_reference("{colors.red.300}", "var(--pd-colors-red-300)")]
#[case::token_function("token(colors.red.300)", "var(--pd-colors-red-300)")]
#[case::missing_token_with_a_fallback("token(colors.nope, blue)", "blue")]
#[case::nested_fallback(
    "token(colors.red.300, token(colors.fooBar, red))",
    "var(--pd-colors-red-300, var(--pd-colors-foo-bar, red))"
)]
#[case::reference_inside_a_value(
    "1px solid {colors.red.300}",
    "1px solid var(--pd-colors-red-300)"
)]
#[case::missing_token_is_escaped(
    "token(spacing.4) token(spacing.nope)",
    r"var(--pd-spacing-4) spacing\.nope"
)]
#[case::color_mix_with_an_opacity_token(
    "token(colors.red.300/half)",
    "color-mix(in srgb, var(--pd-colors-red-300) 50%, transparent)"
)]
#[case::color_mix_with_a_percentage(
    "{colors.red.300/40}",
    "color-mix(in srgb, var(--pd-colors-red-300) 40%, transparent)"
)]
#[case::no_reference("a.b", "a.b")]
#[case::css_variable_fallback(
    "token(colors.red.300, var(--x, var(--y, red)))",
    "var(--pd-colors-red-300, var(--x, var(--y, red)))"
)]
fn testExpandReferences(#[case] value: &str, #[case] expected: &str) {
    assert_eq!(create_tokens().expand_references(value).unwrap(), expected);
}

#[rstest]
#[case::curly_reference("{sizes.sm}", "24rem")]
#[case::token_function("token(spacing.4)", "1rem")]
#[case::missing_token_with_a_fallback("token(spacing.nope, 2px)", r"var(spacing\.nope, \32px)")]
#[case::inside_a_media_query("(min-width: token(breakpoints.md))", "(min-width: 768px)")]
#[case::number("{opacity.half}", "0.5")]
#[case::missing_token_is_escaped("{nope.x} and {colors.red.300}", r"nope\.x and #f00")]
#[case::reference_to_a_reference("token(colors.alias, red)", "var(--pd-colors-red-300, red)")]
#[case::no_reference("no ref", "no ref")]
fn testResolveReferences(#[case] value: &str, #[case] expected: &str) {
    assert_eq!(create_tokens().resolve_references(value).unwrap(), expected);
}

#[test]
fn testExpandReferencesRejectsInvalidColorMix() {
    assert_eq!(
        create_tokens().expand_references("{colors.red.300/abc}"),
        Err(Error::InvalidArgument(
            "Invalid color mix at \"colors.red.300/abc\": \"colors.red.300\"".to_owned()
        ))
    );
}

#[rstest]
#[case::opacity_token("red.300/half", r#"{"invalid":false,"color":"var(--pd-colors-red-300)","value":"color-mix(in srgb, var(--pd-colors-red-300) 50%, transparent)"}"#)]
#[case::float_opacity_token("red.300/seven", r#"{"invalid":false,"color":"var(--pd-colors-red-300)","value":"color-mix(in srgb, var(--pd-colors-red-300) 7.000000000000001%, transparent)"}"#)]
#[case::percentage("red.300/40", r#"{"invalid":false,"color":"var(--pd-colors-red-300)","value":"color-mix(in srgb, var(--pd-colors-red-300) 40%, transparent)"}"#)]
#[case::decimal_percentage("fooBar/12.5", r#"{"invalid":false,"color":"var(--pd-colors-foo-bar)","value":"color-mix(in srgb, var(--pd-colors-foo-bar) 12.5%, transparent)"}"#)]
#[case::zero("red.300/0", r#"{"invalid":false,"color":"var(--pd-colors-red-300)","value":"color-mix(in srgb, var(--pd-colors-red-300) 0%, transparent)"}"#)]
#[case::unknown_color(
    "nope/50",
    r#"{"invalid":false,"color":"nope","value":"color-mix(in srgb, nope 50%, transparent)"}"#
)]
#[case::no_opacity("red.300", r#"{"invalid":true,"value":"red.300"}"#)]
#[case::invalid_opacity("red.300/abc", r#"{"invalid":true,"value":"red.300"}"#)]
#[case::no_color("/50", r#"{"invalid":true,"value":""}"#)]
fn testColorMix(#[case] value: &str, #[case] expected: &str) {
    let mut actual = PhpArray::new();
    match create_tokens().color_mix(value).unwrap() {
        Ok(mix) => {
            actual.insert("invalid", Value::Bool(false));
            actual.insert("color", mix.color.into());
            actual.insert("value", mix.value.into());
        }
        Err(value) => {
            actual.insert("invalid", Value::Bool(true));
            actual.insert("value", value.into());
        }
    }
    assert_same(&actual, expected);
}

#[test]
fn testWithoutPrefix() {
    let tokens = tokens(r#"{"colors": {"red": {"value": "red"}}}"#, "[]").unwrap();
    assert_eq!(tokens.get_var("colors.red"), Some("var(--colors-red)"));
}

#[test]
fn testTokensReferencingEachOtherAreRejected() {
    let error = tokens(
        r#"{"colors": {"a": {"value": "{colors.b}"}, "b": {"value": "{colors.a}"}}}"#,
        "[]",
    )
    .unwrap_err();
    assert_eq!(
        error,
        Error::InvalidArgument("The \"colors.a\" token references itself.".to_owned())
    );
}

#[test]
fn testHashedVariablesAreNotSupported() {
    let empty = PhpArray::new();
    let options = TokensOptions {
        hash: true,
        ..TokensOptions::default()
    };
    assert!(matches!(
        Tokens::new(&empty, &empty, &empty, options),
        Err(Error::UnsupportedStyle(_))
    ));
}
