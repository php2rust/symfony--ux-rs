//! Port of `Symfony\UX\Css\Tests\Engine\BreakpointsTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/BreakpointsTest.php

use symfony_ux_css::engine::breakpoints::Breakpoints;

use crate::json;

fn breakpoints(widths: &str) -> Breakpoints {
    Breakpoints::new(&json(widths)).unwrap()
}

#[test]
fn testKeysStartWithBaseAndFollowTheBreakpointValues() {
    let breakpoints = breakpoints(r#"{"md": "768px", "sm": "640px", "xl": "1280px"}"#);
    assert_eq!(breakpoints.keys, ["base", "sm", "md", "xl"]);
}

#[test]
fn testBreakpointsWithTheSameIntegerPartKeepTheirOrder() {
    let breakpoints = breakpoints(r#"{"sm": "40rem", "md": "40.5rem", "lg": "64rem"}"#);
    assert_eq!(breakpoints.keys, ["base", "sm", "md", "lg"]);
}

#[test]
fn testConditionNamesMatchPandaRuntime() {
    let breakpoints = breakpoints(
        r#"{"sm": "640px", "md": "768px", "lg": "1024px", "xl": "1280px", "2xl": "1536px"}"#,
    );
    assert_eq!(
        breakpoints.condition_names().unwrap(),
        [
            "sm", "smOnly", "smDown", "md", "mdOnly", "mdDown", "lg", "lgOnly", "lgDown", "xl",
            "xlOnly", "xlDown", "2xl", "2xlOnly", "2xlDown", "smToMd", "smToLg", "smToXl",
            "smTo2xl", "mdToLg", "mdToXl", "mdTo2xl", "lgToXl", "lgTo2xl", "xlTo2xl",
        ]
    );
}

#[test]
fn testNoBreakpointsOnlyKeepBase() {
    let breakpoints = breakpoints("[]");
    assert_eq!(breakpoints.keys, ["base"]);
    assert_eq!(breakpoints.condition_names().unwrap(), [] as [String; 0]);
}
