//! Upstream: symfony/ux-toolkit tests/Installer/ComponentNameRewriterTest.php

use symfony_ux_toolkit::installer::ComponentNameRewriter;

use crate::support::load_fixture_kit;

fn rewriter(names: &[&str], prefix: &str) -> ComponentNameRewriter {
    ComponentNameRewriter::new(names.iter().copied(), prefix)
}

#[test]
fn testPrefixesTheComponentsOfTheKit() {
    let rewriter = rewriter(
        &["Button", "Dialog", "Dialog:Trigger", "Card:Header"],
        "ui:",
    );

    assert_eq!(
        rewriter.rewrite(
            r#"<twig:Dialog id="dialog">
    <twig:Dialog:Trigger>
        <twig:Button variant="outline">Open</twig:Button>
    </twig:Dialog:Trigger>
    <twig:Card:Header/>
    {{ component('Button', {variant: 'ghost'}) }}
    {{ component("Dialog:Trigger") }}
</twig:Dialog>"#
        ),
        r#"<twig:ui:Dialog id="dialog">
    <twig:ui:Dialog:Trigger>
        <twig:ui:Button variant="outline">Open</twig:ui:Button>
    </twig:ui:Dialog:Trigger>
    <twig:ui:Card:Header/>
    {{ component('ui:Button', {variant: 'ghost'}) }}
    {{ component("ui:Dialog:Trigger") }}
</twig:ui:Dialog>"#
    );
}

#[test]
fn testPrefixesTagsSpanningSeveralLines() {
    let rewriter = rewriter(&["Button"], "ui:forms:");

    assert_eq!(
        rewriter.rewrite(
            r#"<twig:Button
    variant="ghost"
/>"#
        ),
        r#"<twig:ui:forms:Button
    variant="ghost"
/>"#
    );
}

#[test]
fn testLeavesOtherComponentsUntouched() {
    let contents = r#"<twig:ux:icon name="lucide:x" />
<twig:ButtonGroup><twig:Dialog:Footer /></twig:ButtonGroup>
{{ component('App:Alert') }}
<dialog data-slot="dialog">Button</dialog>"#;

    assert_eq!(
        rewriter(&["Button", "Dialog"], "ui:").rewrite(contents),
        contents
    );
}

#[test]
fn testPrefixesTheComponentsTheKitInstallsThroughThePlaceholder() {
    let kit = load_fixture_kit("with-installation-placeholders");
    let contents = "<twig:Dialog><twig:Dialog:Content /></twig:Dialog> <twig:Notice />";

    assert_eq!(
        ComponentNameRewriter::for_kit(&kit, "ui:")
            .unwrap()
            .rewrite(contents),
        "<twig:ui:Dialog><twig:ui:Dialog:Content /></twig:ui:Dialog> <twig:Notice />"
    );
    assert_eq!(
        ComponentNameRewriter::for_kit(&kit, "")
            .unwrap()
            .rewrite(contents),
        contents
    );
}

#[test]
fn testDoesNothingWithoutPrefix() {
    let contents = "<twig:Button>Click</twig:Button>";

    assert_eq!(rewriter(&["Button"], "").rewrite(contents), contents);
}
