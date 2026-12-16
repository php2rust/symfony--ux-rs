//! Port of tests/Markdown/PopoverExtensionTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/Markdown/PopoverExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark keeps its extensions as Rc"
)]

use std::rc::Rc;

use symfony_ux_toolkit::markdown::extension::popover::PopoverExtension;

use super::{convert, converter, twig};

#[test]
fn testRendersPopover() {
    let converter = converter(vec![Rc::new(PopoverExtension::new(twig()))]);
    let html = convert(&converter, "The prop value (?)[Some **bold** description].");

    assert_eq!(
        concat!(
            "<p>The prop value <span class=\"toolkit-popover\" data-controller=\"toolkit-popover\" data-toolkit-popover-id=\"prop-description-1\">",
            "<button type=\"button\" class=\"toolkit-popover__trigger\" aria-describedby=\"prop-description-1\" data-action=\"toolkit-popover#toggle\">?</button>",
            "<span class=\"toolkit-popover__content\" id=\"prop-description-1\" role=\"tooltip\" data-toolkit-popover-target=\"content\">Some <strong>bold</strong> description</span>",
            "</span>.</p>\n",
        ),
        html
    );
}
