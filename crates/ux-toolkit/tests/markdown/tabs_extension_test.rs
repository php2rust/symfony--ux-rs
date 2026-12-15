//! Port of tests/Markdown/TabsExtensionTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/Markdown/TabsExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark keeps its extensions as Rc"
)]

use std::rc::Rc;

use symfony_ux_toolkit::markdown::extension::tabs::TabsExtension;
use twox_hash::XxHash3_64;

use super::{convert, converter, twig};

/// `hash('xxh3', $data)`.
fn xxh3(data: &str) -> String {
    format!("{:016x}", XxHash3_64::oneshot(data.as_bytes()))
}

#[test]
fn testRendersTwoTabs() {
    let converter = converter(vec![Rc::new(TabsExtension::new(twig()))]);
    let html = convert(
        &converter,
        "::: tabs\n:: tab PHP\nThis is the PHP tab.\n:: tab JavaScript\nThis is the JavaScript tab.\n:::",
    );

    let (php, javascript) = (xxh3("PHP"), xxh3("JavaScript"));
    assert_eq!(
        format!(
            concat!(
                "<div class=\"toolkit-tabs\" data-controller=\"toolkit-tabs\">\n",
                "    <div class=\"toolkit-tabs__list\" role=\"tablist\">\n",
                "                <button type=\"button\" class=\"toolkit-tab\" role=\"tab\" aria-selected=\"true\" data-tab-id=\"{0}\" data-toolkit-tabs-target=\"tab\" data-action=\"toolkit-tabs#select\">PHP</button>\n",
                "                <button type=\"button\" class=\"toolkit-tab\" role=\"tab\" aria-selected=\"false\" data-tab-id=\"{1}\" data-toolkit-tabs-target=\"tab\" data-action=\"toolkit-tabs#select\">JavaScript</button>\n",
                "            </div>\n",
                "        <div class=\"toolkit-tabs__panel\" role=\"tabpanel\" data-tab-id=\"{0}\" data-toolkit-tabs-target=\"panel\">\n",
                "        <p>This is the PHP tab.</p>\n",
                "    </div>\n",
                "        <div class=\"toolkit-tabs__panel\" role=\"tabpanel\" data-tab-id=\"{1}\" data-toolkit-tabs-target=\"panel\" hidden>\n",
                "        <p>This is the JavaScript tab.</p>\n",
                "    </div>\n",
                "    </div>\n\n",
            ),
            php, javascript,
        ),
        html
    );
}
