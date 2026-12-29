//! Port of `Symfony\UX\Css\Tests\Engine\ResetCssTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/ResetCssTest.php

use symfony_ux_css::engine::Engine;
use symfony_ux_css::engine::css::Root;

use crate::json;

/// The reset layer for a `preflight` option and a theme, as JSON.
fn css_with(preflight: &str, theme: &str) -> String {
    let config = format!("{{\"preflight\": {preflight}, \"theme\": {theme}}}");
    let engine = Engine::from_project_config(&json(&config));
    let reset = engine.reset_css().unwrap();
    let stylesheet = engine.stylesheet().unwrap();
    stylesheet.render(&[], &Root::new(), &reset).unwrap()
}

fn css(preflight: &str) -> String {
    css_with(preflight, "[]")
}

#[track_caller]
fn assert_contains(css: &str, text: &str) {
    assert!(css.contains(text), "{text:?} is not in\n{css}");
}

#[test]
fn testTheResetIsWrittenInTheResetLayer() {
    let css = css("true");
    assert!(css.starts_with("@layer reset {\n  html,:host {\n"));
    assert_contains(&css, "\n  img {\n    border-style: none;\n");
    assert_contains(
        &css,
        "\n  [hidden]:where(:not([hidden='until-found'])) {\n    display: none !important;\n",
    );
}

#[test]
fn testValuesGoThroughTheEngine() {
    let css = css("true");
    assert_contains(&css, "-moz-tab-size: 4;");
    assert_contains(&css, "background: transparent;");
}

#[test]
fn testTokensReplaceTheValuesThatNameOne() {
    let theme = r#"{"tokens": {"colors": {"transparent": {"value": "transparent"}}}}"#;
    assert_contains(
        &css_with("true", theme),
        "background: var(--colors-transparent);",
    );
}

#[test]
fn testAParentScopeLimitsTheResetToWhatIsInsideIt() {
    let css = css(r#"{"scope": ".reset", "level": "parent"}"#);
    assert!(!css.contains("html,:host"));
    assert_contains(&css, "\n  .reset {\n    --font-fallback: ");
    assert_contains(&css, "\n  .reset img {\n    border-style: none;\n");
    assert_contains(&css, "\n  .reset ::placeholder {\n");
    assert_contains(
        &css,
        "\n  .reset button,.reset input:where([type='button'], [type='reset'], [type='submit']),.reset ::file-selector-button {\n",
    );
}

#[test]
fn testAnElementScopeLimitsTheResetToTheElementsThatHaveIt() {
    let css = css(r#"{"scope": ".reset", "level": "element"}"#);
    assert!(!css.contains("html,:host"));
    assert_contains(&css, "\n  .reset {\n    --font-fallback: ");
    assert_contains(&css, "\n  img.reset {\n    border-style: none;\n");
    assert_contains(
        &css,
        "\n  *.reset,::before.reset,::after.reset,::backdrop.reset,::file-selector-button.reset {\n",
    );
    assert_contains(&css, "\n  .reset ::selection {\n");
    assert!(!css.contains("::selection.reset"));
}

#[test]
fn testTheParentLevelIsTheDefaultOne() {
    assert_eq!(
        css(r#"{"scope": ".reset"}"#),
        css(r#"{"scope": ".reset", "level": "parent"}"#)
    );
}
