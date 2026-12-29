//! Port of `Symfony\UX\Css\Tests\CssGeneratorTest`.
//!
//! Upstream: symfony/ux-css tests/CssGeneratorTest.php

#[expect(clippy::disallowed_types, reason = "the generator shares its engine")]
use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_ux_css::css_generator::{CssGenerator, Format};
use symfony_ux_css::engine::Engine;

use crate::json;

/// `self::PROJECT`.
const PROJECT: &str = r##"{
    "theme": {
        "tokens": {"colors": {"red": {"value": "#f00"}}, "spacing": {"md": {"value": "1rem"}}},
        "semanticTokens": {"colors": {"primary": {"value": "{colors.red}"}}},
        "breakpoints": {"md": "48rem"}
    }
}"##;

/// `self::STYLES`.
const STYLES: [&str; 2] = [
    r#"{"p": "md", "color": "primary"}"#,
    r#"{"color": "primary", "md": {"p": "md"}}"#,
];

#[expect(clippy::disallowed_types, reason = "the generator shares its engine")]
fn generator(project: &PhpArray) -> CssGenerator {
    CssGenerator::new(Arc::new(Engine::from_project_config(project)))
}

fn generate(generator: &CssGenerator, styles: &[&str], format: Format) -> String {
    let styles: Vec<PhpArray> = styles.iter().map(|style| json(style)).collect();
    generator.generate(&styles, format).unwrap()
}

/// `[...self::PROJECT, 'preflight' => $preflight]`.
fn project_with_preflight(preflight: bool) -> PhpArray {
    let mut project = json(PROJECT);
    project.insert("preflight", Value::Bool(preflight));
    project
}

#[test]
fn testReadableOutput() {
    let css = generate(&generator(&json(PROJECT)), &STYLES, Format::Readable);
    let expected = r"@layer tokens, utilities;

@layer tokens {
  :where(:root, :host) {
    --colors-red: #f00;
    --spacing-md: 1rem;
    --breakpoints-md: 48rem;
    --sizes-breakpoint-md: 48rem;
    --colors-primary: var(--colors-red);
}
}

@layer utilities {
  .p_md {
    padding: var(--spacing-md);
}

  .c_primary {
    color: var(--colors-primary);
}

  @media screen and (min-width: 48rem) {
    .md\:p_md {
      padding: var(--spacing-md);
}
}
}
";
    assert_eq!(css, expected);
}

#[test]
fn testCompactOutput() {
    let css = generate(&generator(&json(PROJECT)), &STYLES, Format::Compact);
    assert_eq!(
        css,
        r"@layer tokens,utilities;@layer tokens{:where(:root, :host){--colors-red:#f00;--spacing-md:1rem;--breakpoints-md:48rem;--sizes-breakpoint-md:48rem;--colors-primary:var(--colors-red)}}@layer utilities{.p_md{padding:var(--spacing-md)}.c_primary{color:var(--colors-primary)}@media screen and (min-width: 48rem){.md\:p_md{padding:var(--spacing-md)}}}"
    );
}

#[test]
#[expect(clippy::literal_string_with_formatting_args, reason = "a CSS rule")]
fn testCompactOutputKeepsImportantAndSelectorLists() {
    let css = generate(
        &generator(&PhpArray::new()),
        &[
            r#"{"color": "red !important"}"#,
            r#"{"_hover": {"color": "blue"}, "_focus": {"color": "blue"}}"#,
        ],
        Format::Compact,
    );
    assert!(css.contains(r".c_red\!{color:red!important}"));
    assert!(css.contains(r".focus\:c_blue:is(:focus, [data-focus]),.hover\:c_blue:is(:hover, [data-hover]){color:blue}"));
}

#[test]
fn testARuleUsedInSeveralPlacesIsWrittenOnce() {
    let styles = [STYLES, STYLES].concat();
    let css = generate(&generator(&json(PROJECT)), &styles, Format::Readable);
    assert_eq!(css.matches(".c_primary {").count(), 1);
}

#[test]
fn testTokensAreWrittenEvenWhenNoStyleUsesThem() {
    let css = generate(&generator(&json(PROJECT)), &[], Format::Readable);
    assert!(css.starts_with("@layer tokens, utilities;\n\n@layer tokens {\n"));
    assert!(!css.contains("@layer utilities {"));
}

#[test]
fn testThePreflightIsWrittenFirstInTheResetLayer() {
    let generator = generator(&project_with_preflight(true));
    let css = generate(&generator, &STYLES, Format::Readable);
    assert!(
        css.starts_with("@layer reset, tokens, utilities;\n\n@layer reset {\n  html,:host {\n")
    );
    let [reset, tokens, utilities] = ["reset", "tokens", "utilities"]
        .map(|name| css.find(&format!("@layer {name} {{")).unwrap());
    assert!(reset < tokens);
    assert!(tokens < utilities);
}

#[test]
fn testTheCompactPreflightIsWrittenFirstToo() {
    let generator = generator(&project_with_preflight(true));
    let css = generate(&generator, &STYLES, Format::Compact);
    assert!(
        css.starts_with("@layer reset,tokens,utilities;@layer reset{html,:host{--font-fallback:")
    );
}

#[test]
fn testThePreflightIsOffByDefault() {
    let without_option = generate(&generator(&json(PROJECT)), &STYLES, Format::Readable);
    let disabled = generator(&project_with_preflight(false));
    assert_eq!(
        generate(&disabled, &STYLES, Format::Readable),
        without_option
    );
    assert!(!without_option.contains("reset"));
}

#[test]
fn testBreakpointsAreTokensToo() {
    let css = generate(&generator(&PhpArray::new()), &[], Format::Readable);
    assert!(css.contains("--breakpoints-md: 768px;\n"));
}

#[test]
#[expect(clippy::disallowed_types, reason = "the generator shares its engine")]
fn testNothingIsWrittenWithoutTokensNorStyles() {
    let generator = CssGenerator::new(Arc::new(Engine::new(PhpArray::new())));
    assert_eq!(generate(&generator, &[], Format::Readable), "");
}
