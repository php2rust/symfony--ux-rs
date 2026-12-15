//! Port of tests/Markdown/FencedCodePreviewExtensionTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/Markdown/FencedCodePreviewExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark keeps its extensions as Rc"
)]

use std::rc::Rc;

use symfony_ux_toolkit::markdown::extension::code_preview::{
    CodePreviewExtension, SharedPreviewUrlGenerator,
};
use symfony_ux_toolkit::markdown::extension::fenced_code_preview::FencedCodePreviewExtension;
use symfony_ux_toolkit::markdown::extension::tabs::TabsExtension;
use symfony_ux_toolkit::markdown::{CodeOptions, PreviewUrlGenerator};

use super::{converter, twig};

/// `convert($markdown, $urlGenerator)`.
fn convert(markdown: &str, url_generator: Option<SharedPreviewUrlGenerator>) -> String {
    let twig = twig();
    let converter = converter(vec![
        Rc::new(TabsExtension::new(Rc::clone(&twig))),
        Rc::new(CodePreviewExtension::new(twig, url_generator)),
        Rc::new(FencedCodePreviewExtension::new()),
    ]);
    super::convert(&converter, markdown)
}

#[test]
fn testPreviewFlaggedFenceBecomesPreviewAndCodeTabs() {
    let html = convert(
        "```twig {\"preview\": true, \"height\": \"300px\"}\n<twig:Button>Hi</twig:Button>\n```",
        None,
    );

    assert!(html.contains("toolkit-tabs"));
    assert!(html.contains(">Preview<"));
    assert!(html.contains(">Code<"));
    assert!(html.contains("toolkit-code-preview--static"));
    assert!(html.contains("language-twig"));
    assert!(html.contains("twig:Button"));
}

#[test]
fn testPlainFenceIsLeftUntouched() {
    let html = convert("```twig\n<twig:Button>Hi</twig:Button>\n```", None);

    assert!(!html.contains("toolkit-tabs"));
    assert!(html.contains("language-twig"));
}

#[test]
fn testJsonFenceWithoutPreviewOptInIsLeftUntouched() {
    // A `filename` (or any non-preview JSON) must not turn the block into preview tabs — the info
    // string is left in place for the host's fenced-code renderer.
    let html = convert(
        "```twig {\"filename\": \"templates/components/Button.html.twig\"}\n<twig:Button>Hi</twig:Button>\n```",
        None,
    );

    assert!(!html.contains("toolkit-tabs"));
    assert!(html.contains("language-twig"));
}

/// The anonymous `PreviewUrlGenerator`: `'https://preview.test/?cc='.$options->collapseClass`.
struct CollapseClassUrlGenerator;

impl PreviewUrlGenerator for CollapseClassUrlGenerator {
    fn generate(&self, _code: &str, options: &CodeOptions) -> Option<String> {
        // (string) true is "1", (string) false is "".
        let collapse_class = if options.collapse_class { "1" } else { "" };
        Some(format!("https://preview.test/?cc={collapse_class}"))
    }
}

#[test]
fn testJsonOptionsAreThreadedToTheLivePreview() {
    let html = convert(
        "```twig {\"preview\": true, \"collapseClass\": true}\n<b>x</b>\n```",
        Some(Rc::new(CollapseClassUrlGenerator)),
    );

    assert!(html.contains("src=\"https://preview.test/?cc=1\""));
}
