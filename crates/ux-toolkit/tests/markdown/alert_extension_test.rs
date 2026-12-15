//! Port of tests/Markdown/AlertExtensionTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/Markdown/AlertExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark keeps its extensions as Rc"
)]

use std::rc::Rc;

use league_commonmark::converter::MarkdownConverter;
use symfony_ux_toolkit::markdown::extension::alert::AlertExtension;

use super::{convert, converter, twig};

/// `createConverter()`.
fn create_converter() -> MarkdownConverter {
    converter(vec![Rc::new(AlertExtension::new(twig()))])
}

#[test]
fn testRendersNoteAlert() {
    let converter = create_converter();
    let html = convert(&converter, "> [!NOTE]\n> This is a note.");

    assert_eq!(
        "<div class=\"toolkit-alert toolkit-alert--note\">\n    <p>This is a note.</p>\n</div>\n\n",
        html
    );
}

#[test]
fn testRendersWarningAlert() {
    let converter = create_converter();
    let html = convert(&converter, "> [!WARNING]\n> This is a warning.");

    assert_eq!(
        "<div class=\"toolkit-alert toolkit-alert--warning\">\n    <p>This is a warning.</p>\n</div>\n\n",
        html
    );
}
