//! Port of `Symfony\UX\Css\Tests\Validation\StyleValidatorTest`.
//!
//! Upstream: symfony/ux-css tests/Validation/StyleValidatorTest.php

#[expect(clippy::disallowed_types, reason = "the validator shares its engine")]
use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_ux_css::engine::Engine;
use symfony_ux_css::exception::Error;
use symfony_ux_css::validation::StyleValidator;

use crate::json;

/// `self::PROJECT`.
const PROJECT: &str = r##"{
    "theme": {
        "tokens": {
            "colors": {"red": {"value": "#f00"}},
            "spacing": {"md": {"value": "1rem"}, "lg": {"value": "2rem"}},
            "letterSpacings": {"tight": {"value": "-0.025em"}},
            "blurs": {"md": {"value": "12px"}}
        },
        "semanticTokens": {
            "colors": {"primary": {"value": "{colors.red}"}, "fg": {"value": "{colors.red}"}}
        }
    }
}"##;

#[expect(clippy::disallowed_types, reason = "the validator shares its engine")]
fn validator(project: &str) -> StyleValidator {
    StyleValidator::new(Arc::new(Engine::from_project_config(&json(project))))
}

/// An `InvalidStyleException` whose message contains `message`.
#[track_caller]
fn assert_rejected(styles: &PhpArray, message: &str) {
    match validator(PROJECT).validate(styles) {
        Err(Error::InvalidStyle(actual)) => assert!(actual.contains(message), "{actual}"),
        other => panic!("not rejected: {other:?}"),
    }
}

#[rstest]
#[case::unknown_property(
    r#"{"colr":"primary"}"#,
    r#"Unknown property "colr". Did you mean "color"?"#
)]
#[case::unknown_condition(
    r#"{"_hovr":{"color":"primary"}}"#,
    r#"Unknown condition "_hovr". Did you mean "_hover"?"#
)]
#[case::unknown_condition_in_a_value(
    r#"{"color":{"base":"fg","_hovr":"primary"}}"#,
    r#"Unknown condition "_hovr" in the value of "color". Did you mean "_hover"?"#
)]
#[case::unknown_token(
    r#"{"color":"primry"}"#,
    r#"Unknown colors token "primry". Did you mean "primary"?"#
)]
#[case::raw_value_without_brackets(r##"{"color":"#fff"}"##, r##"Unknown colors token "#fff"."##)]
#[case::raw_value_without_brackets_no_token_close_to_it(
    r#"{"w":"37ch"}"#,
    r#"Unknown sizes token "37ch". Write a raw value between brackets, like "[37ch]"."#
)]
#[case::unknown_breakpoint(
    r#"{"mdd":{"p":"md"}}"#,
    r#"Unknown property "mdd". Did you mean "md"?"#
)]
#[case::invalid_keyword(
    r#"{"display":"flexx"}"#,
    r#"Invalid value "flexx" for "display". Did you mean "flex"?"#
)]
#[case::base_outside_a_conditional_value(r#"{"base":{"color":"primary"}}"#, r#""base" can only be used inside a conditional value, like { color: { base: 'red', _hover: 'blue' } }."#)]
#[case::unbalanced_double_quote(r#"{"content":"\"a"}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""a" given."#)]
#[case::unbalanced_single_quote(r#"{"fontFamily":"'a"}"#, r#"The value of "fontFamily" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, "'a" given."#)]
#[case::unclosed_string_after_a_closed_one(r#"{"content":"\"a\" \"b"}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""a" "b" given."#)]
#[case::quote_of_the_other_kind_does_not_close_a_string(r#"{"content":"\"a'"}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""a'" given."#)]
#[case::semicolon_in_a_string(r#"{"content":"\"a;b\""}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""a;b"" given."#)]
#[case::closing_brace_in_a_string(r#"{"content":"\"}\""}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""}"" given."#)]
#[case::opening_brace_in_a_string(r#"{"content":"\"{\""}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""{"" given."#)]
#[case::angle_bracket_in_a_string(r#"{"content":"\"<\""}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""<"" given."#)]
#[case::backslash_in_a_string(r#"{"content":"\"\\201D\""}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""\201D"" given."#)]
#[case::comment_in_a_string(r#"{"content":"\"/*\""}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, ""/*"" given."#)]
#[case::new_line_in_a_string(
    r#"{"content":"\"a\nb\""}"#,
    "The value of \"content\" cannot contain \";\", \"{\", \"}\", \"\\\", \"<\", a CSS comment, a line break inside a string or a quote that does not open and close a string, \"\"a\nb\"\" given."
)]
#[case::carriage_return_in_a_string(
    r#"{"content":"\"a\rb\""}"#,
    "The value of \"content\" cannot contain \";\", \"{\", \"}\", \"\\\", \"<\", a CSS comment, a line break inside a string or a quote that does not open and close a string, \"\"a\u{d}b\"\" given."
)]
#[case::quote_breaking_out_of_a_string(r#"{"content":"\"\" } body { color: red; \""}"#, r#"The value of "content" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, """ } body { color: red; "" given."#)]
#[case::quote_in_a_selector_key(
    r#"{"&[data-x=\"y\"]":{"color":"fg"}}"#,
    r#"The key "&[data-x="y"]" cannot contain ";", "{", "}", "\", quotes, "<" or a CSS comment."#
)]
#[case::css_injection(r#"{"w":"[1px;} body{display:none]"}"#, r#"The value of "w" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, "[1px;} body{display:none]" given."#)]
#[case::comment(r#"{"color":"[red /*]"}"#, r#"The value of "color" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, "[red /*]" given."#)]
#[case::backslash(r#"{"color":"[red\\]"}"#, r#"The value of "color" cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string, "[red\]" given."#)]
#[case::brace_in_a_selector_key(
    r#"{"& {":{"color":"fg"}}"#,
    r#"The key "& {" cannot contain ";", "{", "}", "\", quotes, "<" or a CSS comment."#
)]
#[case::declaration_in_a_variable_key(
    r#"{"--x:1;color:red":"1"}"#,
    r#"The key "--x:1;color:red" cannot contain ";", "{", "}", "\", quotes, "<" or a CSS comment."#
)]
#[case::unknown_letterspacings_token(
    r#"{"letterSpacing":"tigt"}"#,
    r#"Unknown letterSpacings token "tigt". Did you mean "tight"?"#
)]
#[case::raw_letterspacings_value_without_brackets(
    r#"{"letterSpacing":"3px"}"#,
    r#"Unknown letterSpacings token "3px". Write a raw value between brackets, like "[3px]"."#
)]
#[case::unknown_blurs_token(
    r#"{"backdropBlur":"mdd"}"#,
    r#"Unknown blurs token "mdd". Did you mean "md"?"#
)]
fn testInvalidStylesAreRejected(#[case] styles: &str, #[case] message: &str) {
    assert_rejected(&json(styles), message);
}

/// The case `object` of `provideInvalidStyles()`.
#[test]
fn a_style_that_is_an_object_is_rejected() {
    assert_rejected(
        &php_array! { "color" => StdClass::object(PhpArray::new()) },
        r#"The value of "color" must be a string, a number or a boolean, "stdClass" given."#,
    );
}

#[test]
fn testValidStylesAreAccepted() {
    let styles = r#"{
        "p": "md",
        "w": "[37ch]",
        "display": "flex",
        "zIndex": 10,
        "color": {"base": "fg", "_hover": "primary", "md": "red"},
        "bg": "primary/50",
        "md": {"p": "lg"},
        "_dark": {"_hover": {"color": "var(--brand)"}},
        "--size": "12px",
        "srOnly": true
    }"#;
    validator(PROJECT).validate(&json(styles)).unwrap();
}

#[rstest]
#[case::empty_content("content", r#""""#)]
#[case::typographic_quote("content", r#""”""#)]
#[case::single_quotes("content", "'→'")]
#[case::string_with_spaces_and_the_other_quote("content", r#""it's""#)]
#[case::two_strings("content", r#""a" "b""#)]
#[case::attr_and_a_string("content", r#"attr(data-label) ": ""#)]
#[case::grid_template_areas("gridTemplateAreas", r#""a b" "c d""#)]
#[case::quotes("quotes", r#""«" "»""#)]
#[case::font_feature_settings("fontFeatureSettings", r#""cv02", "cv03""#)]
#[case::font_family_as_a_raw_value_no_fonts_token_is_declared(
    "fontFamily",
    r#"["Inter var", sans-serif]"#
)]
fn testCompleteCssStringsAreAccepted(#[case] property: &str, #[case] value: &str) {
    let validator = validator(PROJECT);
    validator
        .validate(&php_array! { property => value })
        .unwrap();
    let nested = php_array! {
        "_before" => php_array! { property => php_array! { "base" => value, "md" => value } },
    };
    validator.validate(&nested).unwrap();
}

#[test]
fn testCssWideKeywordsAreAcceptedWithStrictTokens() {
    let styles = r#"{"color": "inherit", "p": "initial", "m": "unset", "bg": "revert", "gap": "revert-layer"}"#;
    validator(PROJECT).validate(&json(styles)).unwrap();
}

#[test]
fn testACategoryWithNoTokenAcceptsRawValuesAndItsKeywords() {
    let styles = r#"{"fontSize": "[18px]", "fontWeight": "bold", "zIndex": 10, "opacity": 0.5}"#;
    validator(PROJECT).validate(&json(styles)).unwrap();
}

#[test]
fn testACategoryWithNoTokenAcceptsAnyValueOfTheCssProperty() {
    let styles = r#"{
        "fontSize": "lg",
        "borderWidth": "1px",
        "opacity": "0.5",
        "containerName": "sidebar",
        "cursor": "click",
        "aspectRatio": "wide",
        "border": "1px solid red"
    }"#;
    validator(PROJECT).validate(&json(styles)).unwrap();
}

#[test]
fn testACategoryWithTokensStillRefusesAnUnknownString() {
    assert_rejected(
        &json(r#"{"letterSpacing": "3px"}"#),
        r#"Unknown letterSpacings token "3px". Write a raw value between brackets, like "[3px]"."#,
    );
}

#[test]
fn testTheTokensOfTheNewCategoriesAreAcceptedAsWellAsRawValuesBetweenBrackets() {
    let project = r#"{
        "theme": {
            "tokens": {
                "letterSpacings": {"tight": {"value": "-0.025em"}},
                "blurs": {"md": {"value": "12px"}},
                "borders": {"subtle": {"value": "1px solid #ccc"}}
            }
        }
    }"#;
    let styles = r#"{
        "letterSpacing": "tight",
        "backdropBlur": "md",
        "border": "subtle",
        "aspectRatio": "[16 / 9]",
        "cursor": "pointer"
    }"#;
    validator(project).validate(&json(styles)).unwrap();
}

#[test]
fn testRawValuesAreAcceptedWithoutStrictTokens() {
    let validator = validator(PROJECT).strict_tokens(false);
    validator
        .validate(&json(r##"{"color": "#fff", "p": "3px"}"##))
        .unwrap();
}

#[test]
fn testAnyKeywordIsAcceptedWithoutStrictPropertyValues() {
    let validator = validator(PROJECT)
        .strict_tokens(false)
        .strict_property_values(false);
    validator
        .validate(&json(r#"{"display": "flexx"}"#))
        .unwrap();
}
