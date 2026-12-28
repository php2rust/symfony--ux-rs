//! Port of `Symfony\UX\Css\Tests\Engine\SelectorsTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/SelectorsTest.php

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_ux_css::engine::selectors::extract_trailing_pseudos;

use crate::assert_same;

#[rstest]
#[case::a_pseudo_element_alone("::selection", r#"["::selection",""]"#)]
#[case::after_a_compound_selector("a::before", r#"["::before","a"]"#)]
#[case::after_a_combinator(".card ::after", r#"["::after",".card "]"#)]
#[case::with_an_argument("p::part(label)", r#"["::part(label)","p"]"#)]
#[case::several_in_a_row("a::before::after", r#"["::before::after","a"]"#)]
#[case::shared_by_a_list("a::before, b::before", r#"["::before","a, b"]"#)]
#[case::different_in_a_list("::before, ::after", r#"[null,"::before, ::after"]"#)]
#[case::missing_from_a_part_of_the_list("a, b::before", r#"[null,"a, b::before"]"#)]
#[case::a_pseudo_class(":-moz-focusring", r#"[null,":-moz-focusring"]"#)]
#[case::no_pseudo_element("input:where([type=button])", r#"[null,"input:where([type=button])"]"#)]
fn testExtractTrailingPseudos(#[case] selector: &str, #[case] expected: &str) {
    let (trailing, rebuilt) = extract_trailing_pseudos(selector);
    let actual = [trailing.map_or(Value::Null, Value::from), rebuilt.into()];
    assert_same(&PhpArray::list(actual), expected);
}
