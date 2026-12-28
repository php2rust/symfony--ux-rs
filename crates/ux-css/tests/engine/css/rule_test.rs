//! Port of `Symfony\UX\Css\Tests\Engine\Css\RuleTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/Css/RuleTest.php

use php_value::Value;
use rstest::rstest;
use symfony_ux_css::engine::css::root::selectors;

use crate::{json, text};

#[rstest]
#[case::one_selector(".c_red", r#"[".c_red"]"#)]
#[case::nothing("", "[]")]
#[case::only_spaces("   ", "[]")]
#[case::spaces_around("  .c_red  ", r#"[".c_red"]"#)]
#[case::a_list(".a, .b ,.c", r#"[".a",".b",".c"]"#)]
#[case::a_trailing_comma(".a, ", r#"[".a"]"#)]
#[case::a_leading_comma(", .a", r#"[".a"]"#)]
#[case::a_comma_in_parentheses(":is(:hover, [data-hover])", r#"[":is(:hover, [data-hover])"]"#)]
#[case::a_list_of_parentheses(":is(:a, :b), :is(:c, :d)", r#"[":is(:a, :b)",":is(:c, :d)"]"#)]
#[case::an_unbalanced_closing_parenthesis(".a), .b", r#"[".a)",".b"]"#)]
#[case::a_comma_in_double_quotes(r#"[title="a, b"]"#, r#"["[title=\"a, b\"]"]"#)]
#[case::a_comma_in_single_quotes("[title='a, b']", r#"["[title='a, b']"]"#)]
#[case::an_escaped_comma(r".a\,b, .c", r#"[".a\\,b",".c"]"#)]
#[case::an_escaped_quote(r#"[title="a\",b"], .c"#, r#"["[title=\"a\\\",b\"]",".c"]"#)]
#[case::an_escaped_class_of_the_engine(r".\[\&\>svg\]\:size_4", r#"[".\\[\\&\\>svg\\]\\:size_4"]"#)]
#[case::a_multibyte_selector(".c_é, .c_日本", r#"[".c_é",".c_日本"]"#)]
#[case::a_multibyte_selector_alone(".c_日本", r#"[".c_日本"]"#)]
fn testSelectorsSplitOnCommasOutsideParenthesesAndQuotes(
    #[case] selector: &str,
    #[case] expected: &str,
) {
    let expected = json(expected);
    let expected: Vec<&str> = expected.values().map(|value: &Value| text(value)).collect();
    assert_eq!(selectors(selector), expected);
}
