//! Port of tests/Markdown/PreviewTabsBuilderTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/Markdown/PreviewTabsBuilderTest.php

use league_commonmark::extension::common_mark::node::block::FencedCode;
use league_commonmark::node::Node;
use symfony_ux_toolkit::markdown::{CodeOptions, PreviewTabsBuilder};

/// `findFencedCode($node)?->getInfo()`: the info string of the first
/// `FencedCode`.
fn find_fenced_code_info(node: &Node) -> Option<String> {
    node.iterator(0)
        .find_map(|child| child.downcast::<FencedCode>().map(|code| code.info.clone()))
        .flatten()
}

#[test]
fn testCodeTabCarriesTheCollapseClassOptionForHostStyling() {
    // The code tab is styled by the host (ux.symfony.com collapses long class attributes), so that
    // option travels through the FencedCode info string; height is a Preview-tab concern and stays out.
    let tabs = PreviewTabsBuilder::build("<twig:Button />", &CodeOptions::new(None, true), "twig")
        .unwrap();

    assert_eq!(
        Some("twig {\"collapseClass\":true}".to_owned()),
        find_fenced_code_info(&tabs)
    );
}

#[test]
fn testCodeTabHasBareLanguageWhenCollapseClassIsOff() {
    let tabs =
        PreviewTabsBuilder::build("<twig:Button />", &CodeOptions::default(), "twig").unwrap();

    assert_eq!(Some("twig".to_owned()), find_fenced_code_info(&tabs));
}
