//! Port of `Symfony\UX\Css\Tests\Engine\StaticCssTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/StaticCssTest.php

use symfony_ux_css::engine::{Engine, static_css};

use crate::{assert_same_list, json};

#[test]
fn testTheWildcardOfAShorthandExpandsToTheValuesOfItsProperty() {
    let engine = Engine::from_project_config(&json(
        r#"{"theme": {"tokens": {"spacing": {"sm": {"value": "0.5rem"}}}}}"#,
    ));
    let styles = static_css::styles(&engine, &json(r#"[{"properties": {"p": ["*"]}}]"#));
    assert_same_list(styles.unwrap(), r#"[{"p": "sm"}, {"p": "-sm"}]"#);
}
