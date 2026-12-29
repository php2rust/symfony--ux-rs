//! Port of `Symfony\UX\Css\Tests\Engine\Css\OptimizerTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/Css/OptimizerTest.php

use symfony_ux_css::engine::css::{NodeId, NodeKind, Root, optimizer};

/// A `utilities` layer, and the root that holds it.
fn layer() -> (Root, NodeId) {
    let mut root = Root::new();
    let layer = root.create_in(Root::ROOT, NodeKind::at_rule("layer", "utilities"));
    (root, layer)
}

/// `rule()`, in a container.
fn rule(root: &mut Root, container: NodeId, selector: &str, declarations: &[(&str, &str)]) {
    let rule = root.create_in(container, NodeKind::rule(selector));
    for (property, value) in declarations {
        root.create_in(rule, NodeKind::declaration(*property, *value, false));
    }
}

/// `media()`, with one rule of one declaration, in a container.
fn media(
    root: &mut Root,
    container: NodeId,
    params: &str,
    selector: &str,
    declaration: (&str, &str),
) {
    let media = root.create_in(container, NodeKind::at_rule("media", params));
    rule(root, media, selector, &[declaration]);
}

#[test]
fn testAnEmptyLayerPrintsNothing() {
    assert_eq!(optimizer::to_css(layer().0), "");
}

#[test]
fn testRulesWithIdenticalDeclarationsAreMergedLikePanda() {
    let (mut root, layer) = layer();
    let red = [("color", "red")];
    rule(
        &mut root,
        layer,
        r".focus\:c_red:is(:focus, [data-focus])",
        &red,
    );
    rule(
        &mut root,
        layer,
        r".hover\:c_red:is(:hover, [data-hover])",
        &red,
    );
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n\n  .focus\\:c_red:is(:focus, [data-focus]),.hover\\:c_red:is(:hover, [data-hover]) {\n    color: red;\n}\n}"
    );
}

#[test]
fn testMediaQueriesWithTheSameParamsAreMerged() {
    let (mut root, layer) = layer();
    let query = "screen and (min-width: 48rem)";
    rule(&mut root, layer, ".c_red", &[("color", "red")]);
    media(
        &mut root,
        layer,
        query,
        r".md\:bg_red",
        ("background", "red"),
    );
    media(&mut root, layer, query, r".md\:c_red", ("color", "red"));
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n  .c_red {\n    color: red;\n}\n\n  @media screen and (min-width: 48rem) {\n    .md\\:bg_red {\n      background: red;\n}\n    .md\\:c_red {\n      color: red;\n}\n}\n}"
    );
}

#[test]
fn testMediaQueriesMoveAfterOtherNodesButSupportsDoesNot() {
    let (mut root, layer) = layer();
    let query = "screen and (min-width: 48rem)";
    media(&mut root, layer, query, r".md\:c_green", ("color", "green"));
    rule(&mut root, layer, ".bg_blue", &[("background", "blue")]);
    let supports = root.create_in(layer, NodeKind::at_rule("supports", "(display: grid)"));
    rule(&mut root, supports, ".supports", &[("color", "red")]);
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n  .bg_blue {\n    background: blue;\n}\n\n  @supports (display: grid) {\n    .supports {\n      color: red;\n}\n}\n\n  @media screen and (min-width: 48rem) {\n    .md\\:c_green {\n      color: green;\n}\n}\n}"
    );
}

#[test]
fn testMediaQueriesAreSortedMobileFirst() {
    let (mut root, layer) = layer();
    for (width, selector, color) in [
        ("64rem", r".lg\:c_red", "red"),
        ("40rem", r".sm\:c_red", "blue"),
    ] {
        let query = format!("screen and (min-width: {width})");
        media(&mut root, layer, &query, selector, ("color", color));
    }
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n  @media screen and (min-width: 40rem) {\n    .sm\\:c_red {\n      color: blue;\n}\n}\n\n  @media screen and (min-width: 64rem) {\n    .lg\\:c_red {\n      color: red;\n}\n}\n}"
    );
}

#[test]
fn testRulesWithSeveralDeclarationsKeepOneLinePerDeclaration() {
    let (mut root, layer) = layer();
    let hidden = [("position", "absolute"), ("width", "1px")];
    rule(&mut root, layer, ".sr_true", &hidden);
    rule(&mut root, layer, ".c_red", &[("color", "red")]);
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n  .sr_true {\n    position: absolute;\n    width: 1px;\n}\n\n  .c_red {\n    color: red;\n}\n}"
    );
}

#[test]
fn testDuplicateRulesKeepTheLastOneLikePostcss() {
    let (mut root, layer) = layer();
    rule(&mut root, layer, ".c_red", &[("color", "red")]);
    rule(&mut root, layer, ".c_red", &[("color", "red")]);
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n\n  .c_red {\n    color: red;\n}\n}"
    );
}

#[test]
fn testDuplicateDeclarationsKeepTheLastOneLikePostcss() {
    let (mut root, layer) = layer();
    let declarations = [("color", "red"), ("margin", "0"), ("color", "red")];
    rule(&mut root, layer, ".c_red", &declarations);
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n  .c_red {\n    margin: 0;\n    color: red;\n}\n}"
    );
}

#[test]
fn testAnImportantDeclarationDoesNotDuplicateThePlainOne() {
    let (mut root, layer) = layer();
    let rule = root.create_in(layer, NodeKind::rule(".c_red"));
    for important in [false, true] {
        root.create_in(rule, NodeKind::declaration("color", "red", important));
    }
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n  .c_red {\n    color: red;\n    color: red !important;\n}\n}"
    );
}

#[test]
fn testARuleEmptiedByALaterRuleOfTheSameSelectorIsDiscarded() {
    let (mut root, layer) = layer();
    rule(&mut root, layer, ".c_red", &[("color", "red")]);
    rule(&mut root, layer, ".bg_blue", &[("background", "blue")]);
    rule(
        &mut root,
        layer,
        ".c_red",
        &[("color", "red"), ("margin", "0")],
    );
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n\n  .bg_blue {\n    background: blue;\n}\n\n  .c_red {\n    color: red;\n    margin: 0;\n}\n}"
    );
}

#[test]
fn testAtRulesOnlyDeduplicateWhenTheirChildrenAlreadyMatch() {
    let (mut root, layer) = layer();
    for count in [2, 1] {
        let supports = root.create_in(layer, NodeKind::at_rule("supports", "(display: grid)"));
        for _ in 0..count {
            rule(&mut root, supports, ".c_red", &[("color", "red")]);
        }
    }
    assert_eq!(
        optimizer::to_css(root),
        "@layer utilities {\n  @supports (display: grid) {\n    .c_red,.c_red {\n      color: red;\n}\n}\n}"
    );
}
