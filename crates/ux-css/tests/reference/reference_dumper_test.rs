//! Port of `Symfony\UX\Css\Tests\Reference\ReferenceDumperTest`.
//!
//! The two tests that run `PHPStan` on the file are not ported: the snapshot
//! is the file that upstream gives to `PHPStan`.
//!
//! Upstream: symfony/ux-css tests/Reference/ReferenceDumperTest.php

use std::fs;
#[expect(clippy::disallowed_types, reason = "the validator shares its engine")]
use std::sync::Arc;

use symfony_ux_css::engine::Engine;
use symfony_ux_css::reference::ReferenceDumper;
use symfony_ux_css::validation::StyleValidator;

use crate::{fixtures, json};

/// `self::PROJECT`, with more colors, semantic colors and sections.
fn project(colors: &str, semantic: &str, tokens: &str, more: &str) -> String {
    format!(
        r##"{{
            "conditions": {{"expanded": "&[aria-expanded=true]"}},
            "theme": {{
                "breakpoints": {{"sm": "40rem", "md": "48rem"}},
                "tokens": {{
                    "colors": {{"blue": {{"500": {{"value": "#3b82f6"}}}}{colors}}},
                    "spacing": {{"sm": {{"value": "0.5rem"}}, "md": {{"value": "1rem"}}}}{tokens}
                }},
                "semanticTokens": {{
                    "colors": {{"primary": {{"value": "{{colors.blue.500}}"}}{semantic}}}
                }}
            }}{more}
        }}"##
    )
}

#[expect(clippy::disallowed_types, reason = "the validator shares its engine")]
fn dump(project: &str) -> String {
    let engine = Arc::new(Engine::from_project_config(&json(project)));
    ReferenceDumper::new(&StyleValidator::new(engine))
        .dump()
        .unwrap()
}

#[test]
fn testTheReferenceMatchesItsSnapshot() {
    let snapshot = fs::read_to_string(fixtures().join("reference/reference_css.php")).unwrap();
    let reference = dump(&project("", "", "", ""));
    let snapshot = snapshot.replace("\r\n", "\n");
    for (line, (actual, expected)) in reference.lines().zip(snapshot.lines()).enumerate() {
        assert_eq!(actual, expected, "line {}", line + 1);
    }
    assert_eq!(reference.len(), snapshot.len());
}

#[test]
fn testTheSameConfigGivesTheSameReference() {
    let project = project("", "", "", "");
    assert_eq!(dump(&project), dump(&project));
}

#[test]
fn testTheReferenceListsTheValueOfEachTokenByCategory() {
    let reference = dump(&project(
        r##", "white": {"value": "#fff"}"##,
        r#", "fg": {"value": {"base": "{colors.primary}", "_dark": "{colors.white}"}}"#,
        "",
        "",
    ));
    assert!(reference.contains("    public const TOKENS = ["));
    let colors = "        'colors' => [
            'blue.500' => '#3b82f6',
            'white' => '#fff',
            'primary' => '#3b82f6',
            'fg' => '#3b82f6',
        ],";
    assert!(reference.contains(colors));
    let spacing = "        'spacing' => [
            'sm' => '0.5rem',
            'md' => '1rem',
            '-sm' => '-0.5rem',
            '-md' => '-1rem',
        ],";
    assert!(reference.contains(spacing));
}

#[test]
fn testAnAliasIsNeverNamedAfterAnotherPropertyOrCategory() {
    let reference = dump(&project("", "", "", ""));
    assert!(reference.contains("\n *     gridColumn?: GridColumnValue|"));
    assert!(reference.contains("\n *     aspectRatio?: AspectRatioValue|"));
    for line in reference.lines() {
        assert!(!line.contains("?: AspectRatioValue|") || line.contains(" aspectRatio?: "));
    }
}

#[test]
fn testAUtilityOfTheProjectIsListedWithItsValues() {
    let reference = dump(&project(
        "",
        "",
        "",
        r#", "utilities": {"scrollTargetGroup": {"values": ["none", "auto"]}}"#,
    ));
    assert!(reference.contains(" * @psalm-type ScrollTargetGroupValue = 'auto'|'none'|string\n"));
    assert!(reference.contains(" *     scrollTargetGroup?: ScrollTargetGroupValue|"));
}

#[test]
fn testTokenNamesThatPhpDocCannotHoldAreLeftToString() {
    let sizes = r#", "sizes": {
        "it's": {"value": "1px"},
        "back\\slash": {"value": "2px"},
        "with space": {"value": "3px"},
        "2xl": {"value": "4px"}
    }"#;
    let reference = dump(&project("", "", sizes, ""));
    assert!(reference.contains("'with space'"));
    assert!(reference.contains("'2xl'"));
    assert!(!reference.contains("it's"));
    assert!(!reference.contains("back\\slash\n"));
}
