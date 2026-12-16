//! Port of tests/Markdown/CodePreviewExtensionTest.php. The stub
//! `ChildNodeRendererInterface` renders nothing.
//!
//! Upstream: symfony/ux-toolkit tests/Markdown/CodePreviewExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the renderer takes the URL generator as Rc"
)]

use std::rc::Rc;

use league_commonmark::exception::Result;
use league_commonmark::node::Node;
use league_commonmark::renderer::{ChildNodeRendererInterface, NodeRendererInterface};
use symfony_ux_toolkit::markdown::extension::code_preview::{
    CodePreview, CodePreviewRenderer, SharedPreviewUrlGenerator,
};
use symfony_ux_toolkit::markdown::{CodeOptions, PreviewUrlGenerator};

use super::twig;

/// `$this->createStub(ChildNodeRendererInterface::class)`.
struct StubChildNodeRenderer;

impl ChildNodeRendererInterface for StubChildNodeRenderer {
    fn render_nodes(&self, _nodes: &[Node]) -> Result<String> {
        Ok(String::new())
    }

    fn get_block_separator(&self) -> Result<String> {
        Ok(String::new())
    }

    fn get_inner_separator(&self) -> Result<String> {
        Ok(String::new())
    }
}

/// The anonymous `PreviewUrlGenerator`.
struct ExampleUrlGenerator;

impl PreviewUrlGenerator for ExampleUrlGenerator {
    fn generate(&self, _code: &str, _options: &CodeOptions) -> Option<String> {
        Some("https://example.test/preview".to_owned())
    }
}

/// `render($node, $urlGenerator)`.
fn render(node: &Node, url_generator: Option<SharedPreviewUrlGenerator>) -> String {
    let renderer = CodePreviewRenderer::new(twig(), url_generator);

    renderer
        .render(node, &StubChildNodeRenderer)
        .unwrap()
        .unwrap()
        .to_string()
}

#[test]
fn testRendersLiveIframeWhenUrlGeneratorReturnsUrl() {
    let html = render(
        &CodePreview::node("<twig:Button>Hi</twig:Button>", CodeOptions::default()),
        Some(Rc::new(ExampleUrlGenerator)),
    );

    assert!(html.contains("<iframe"));
    assert!(html.contains("src=\"https://example.test/preview\""));
}

#[test]
fn testRendersStaticBlockWhenNoUrlGeneratorConfigured() {
    let html = render(
        &CodePreview::node(
            "<twig:Button>Hi & bye</twig:Button>",
            CodeOptions::default(),
        ),
        None,
    );

    assert!(!html.contains("<iframe"));
    assert!(html.contains("<pre"));
    // The code is shown verbatim and HTML-escaped, never executed.
    assert!(html.contains("&lt;twig:Button&gt;Hi &amp; bye&lt;/twig:Button&gt;"));
}
