//! Upstream: symfony/ux-turbo tests/Twig/FrameLayoutTest.php
//!
//! The `ChainLoader` of upstream's `setUp()` (an empty `ArrayLoader` and
//! the `templates/` directory as `@Turbo`), plus the `ArrayLoader` of
//! each method's `child.html.twig`, is the compiled set of that method
//! (build.rs).

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its loader as Rc"
)]

use std::rc::Rc;

use php_value::PhpArray;
use twig::Environment;
use twig::loader::{CompiledArrayLoader, CompiledEntry};

use crate::generated::frame_layout;

/// `new Environment($this->loader)` over a compiled set.
fn twig(templates: &'static [CompiledEntry]) -> Environment {
    let twig = Environment::new(Vec::new()).unwrap();
    twig.set_loader(Rc::new(CompiledArrayLoader { templates }));
    twig
}

/// `$this->twig->render($name)`.
fn render(templates: &'static [CompiledEntry], name: &str) -> String {
    let html = twig(templates)
        .render(name.as_bytes(), PhpArray::default())
        .unwrap();
    String::from_utf8(html).unwrap()
}

#[test]
fn testRendersMinimalHtmlStructure() {
    let result = render(
        frame_layout::layout::TEMPLATES,
        "@Turbo/layouts/frame.html.twig",
    );
    assert!(result.contains("<!DOCTYPE html>"));
    assert!(result.contains("<html>"));
    assert!(result.contains("<head>"));
    assert!(result.contains("<body>"));
}

#[test]
fn testHeadBlockIsOverridable() {
    let result = render(frame_layout::head::TEMPLATES, "child.html.twig");
    assert!(result.contains("<meta name=\"test\" content=\"present\">"));
    assert!(!result.contains("<nav"));
}

#[test]
fn testBodyBlockIsOverridable() {
    let result = render(frame_layout::body::TEMPLATES, "child.html.twig");
    assert!(result.contains("<turbo-frame id=\"test\">content</turbo-frame>"));
}

#[test]
fn testHeadAndBodyBlocksAreIndependent() {
    let result = render(frame_layout::head_and_body::TEMPLATES, "child.html.twig");
    assert!(result.contains("<meta name=\"test\" content=\"present\">"));
    assert!(result.contains("<turbo-frame id=\"test\">content</turbo-frame>"));
}
