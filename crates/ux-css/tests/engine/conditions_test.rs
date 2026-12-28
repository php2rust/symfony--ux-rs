//! Port of `Symfony\UX\Css\Tests\Engine\ConditionsTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/ConditionsTest.php

use rstest::rstest;
use symfony_ux_css::engine::breakpoints::Breakpoints;
use symfony_ux_css::engine::conditions::{ConditionSources, Conditions};

use crate::json;

fn conditions() -> Conditions {
    Conditions::new(
        &json(r#"{"hover": "&:is(:hover, [data-hover])", "dark": "[data-theme=dark] &"}"#),
        Breakpoints::new(&json(r#"{"sm": "640px", "md": "768px"}"#)).unwrap(),
        &ConditionSources {
            container_sizes: json(r#"{"sm": "24rem"}"#),
            container_names: vec!["sidebar".to_owned()],
            themes: json(r#"{"pastel": []}"#),
        },
    )
    .unwrap()
}

#[rstest]
#[case::declared_condition("_hover", true)]
#[case::declared_condition_without_underscore("hover", false)]
#[case::breakpoint("sm", true)]
#[case::breakpoint_range("smToMd", true)]
#[case::breakpoint_down("mdDown", true)]
#[case::container_size("@/sm", true)]
#[case::named_container_size("@sidebar/sm", true)]
#[case::theme("_themePastel", true)]
#[case::base("base", true)]
#[case::arbitrary_selector("&:focus", true)]
#[case::arbitrary_at_rule("@media print", true)]
#[case::property("color", false)]
fn testIsCondition(#[case] key: &str, #[case] expected: bool) {
    assert_eq!(conditions().is_condition(key), expected);
}

#[test]
fn testFinalizeStripsUnderscoresAndWrapsArbitraryConditions() {
    let keys = [
        "_hover",
        "md",
        "&:focus",
        " [dir=rtl] & ",
        "@media print",
        "unknown",
    ];
    assert_eq!(
        conditions().finalize(&keys.map(str::to_owned)),
        [
            "hover",
            "md",
            "[&:focus]",
            "[[dir=rtl]_&]",
            "[@media_print]",
            "unknown"
        ]
    );
}
