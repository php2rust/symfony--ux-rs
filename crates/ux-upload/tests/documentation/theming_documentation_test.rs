//! Port of `ThemingDocumentationTest`. The crate has no `doc` and
//! `assets/src` directories: the tests read the published files that the
//! package builds from these sources.
//!
//! Upstream: symfony/ux-upload tests/Documentation/ThemingDocumentationTest.php

use std::fs;

use rstest::rstest;
use serde_json::Value as Json;

const FORM_THEME: &str = include_str!("../../templates/form_theme.html.twig");
const STYLESHEET: &str = include_str!("../../assets/dist/style.min.css");
const CONTROLLER: &str = include_str!("../../assets/dist/upload_controller.js");
const PACKAGE: &str = include_str!("../../assets/package.json");

/// The properties that `doc/customization.rst` names.
const DOCUMENTED_PROPERTIES: [&str; 10] = [
    "--ux-upload-accent",
    "--ux-upload-accent-strong",
    "--ux-upload-bg",
    "--ux-upload-bg-muted",
    "--ux-upload-border",
    "--ux-upload-danger",
    "--ux-upload-gap",
    "--ux-upload-muted",
    "--ux-upload-radius",
    "--ux-upload-text",
];

#[rstest]
fn testEveryDocumentedCssCustomPropertyIsConsumedByAPublishedStylesheet() {
    for property in DOCUMENTED_PROPERTIES {
        assert!(STYLESHEET.contains(property), "{property}");
    }
}

#[rstest]
fn testFormThemeContainsThePublicBlockContract() {
    assert!(!FORM_THEME.contains("<style"));
    assert!(!FORM_THEME.contains("|raw"));
    assert!(FORM_THEME.contains("{{ block('attributes') }}"));
    let templates = concat!(env!("CARGO_MANIFEST_DIR"), "/templates");
    let names: Vec<_> = fs::read_dir(templates)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    for name in ["bootstrap_5.html.twig", "tailwind_5.html.twig", "upload"] {
        assert!(!names.iter().any(|existing| existing == name), "{name}");
    }
}

#[rstest]
fn testEveryPublicRenderingBlockIsDefinedAndComposedByTwig() {
    let blocks = [
        "ux_upload_row",
        "ux_upload_widget",
        "ux_upload_picker",
        "ux_upload_item",
        "ux_upload_visual",
        "ux_upload_progress",
        "ux_upload_actions",
        "ux_upload_summary",
        "ux_upload_client_errors",
        "ux_upload_start",
    ];
    for block in blocks {
        assert!(
            FORM_THEME.contains(&format!("{{% block {block}")),
            "{block}"
        );
    }
    for block in &blocks[2..] {
        assert!(FORM_THEME.contains(&format!("block('{block}')")), "{block}");
    }
    // the published file has the preview cache too, which draws on a canvas
    let created: Vec<_> = CONTROLLER
        .split("document.createElement(")
        .skip(1)
        .collect();
    assert_eq!(created.len(), 1);
    assert!(created[0].starts_with("\"canvas\")"));
    assert!(!CONTROLLER.contains(".innerHTML"));
}

#[rstest]
fn testPublishedStylesheetIsAnOptionalAssetMapperChoice() {
    let package: Json = serde_json::from_str(PACKAGE).unwrap();
    let autoimport = &package["symfony"]["controllers"]["upload"]["autoimport"];
    assert_eq!(
        autoimport["@symfony/ux-upload/dist/style.min.css"],
        Json::Bool(false)
    );
    assert_ne!(STYLESHEET, "");
}
