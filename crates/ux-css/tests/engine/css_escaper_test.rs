//! Port of `Symfony\UX\Css\Tests\Engine\CssEscaperTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/CssEscaperTest.php

use php_value::{PhpString, Value, php_array};
use rstest::rstest;
use symfony_ux_css::engine::Engine;
use symfony_ux_css::engine::css_escaper::escape;
use symfony_ux_css::exception::Error;

use crate::json;

#[rstest]
#[case::simple("a0b", "a0b")]
#[case::simple_with_underscore("bg_red", "bg_red")]
#[case::leading_digit("0a", r"\30a")]
#[case::leading_dash_and_digit("-0a", r"-\30a")]
#[case::breakpoint_prefix("2xl:bg_red", r"\32xl\:bg_red")]
#[case::decimal("m_0.5", r"m_0\.5")]
#[case::important("m_0.5!", r"m_0\.5\!")]
#[case::invalid_characters("w:_$-1/2", r"w\:_\$-1\/2")]
#[case::css_variable("--a", r"\--a")]
#[case::non_ascii_kept("\u{80}-_©", "\u{80}-_©")]
#[case::space_and_bang(" !xy", r"\ \!xy")]
#[case::control_characters("\u{1}\u{2}\u{1e}\u{1f}", r"\1\2\1e\1f")]
#[case::brackets("decoration-[#ccc]", r"decoration-\[\#ccc\]")]
#[case::arbitrary_at_rule("[@media]:bg_red", r"\[\@media\]\:bg_red")]
#[case::slash("bg-red-500/50", r"bg-red-500\/50")]
#[case::arbitrary_value("p-[8px_4px]", r"p-\[8px_4px\]")]
#[case::fraction("w_1/3", r"w_1\/3")]
#[case::url(
    "hover:bg-[url('https://github.com/img.png')]",
    r"hover\:bg-\[url\(\'https\:\/\/github\.com\/img\.png\'\)\]"
)]
#[case::leading_non_ascii_digit("٣xl:bg_red", r"٣xl\:bg_red")]
#[case::leading_fullwidth_digit("１a", "１a")]
#[case::dash_then_non_ascii_digit("-٣a", r"\-٣a")]
fn testEscapeMatchesPanda(#[case] class_name: &str, #[case] expected: &str) {
    assert_eq!(escape(class_name), expected);
}

#[test]
fn testCharactersOutsideTheBasicMultilingualPlaneAreKept() {
    assert_eq!(escape("c_👋"), "c_👋");
}

/// `escape()` takes UTF-8 text only in Rust; the engine refuses other text
/// before, with the same exception.
#[test]
fn testInvalidUtf8IsRejected() {
    let engine = Engine::from_project_config(&json("[]"));
    let value = Value::from(PhpString::from(&b"\xFF"[..]));
    let styles = php_array! { "color" => value };
    assert!(matches!(
        engine.class_names(&styles),
        Err(Error::InvalidArgument(_))
    ));
}
