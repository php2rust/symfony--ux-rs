//! Port of tests/Functional/ComponentsRenderingTest.php.
//!
//! The data provider's 1,821 cases run in the one test, on one booted
//! kernel (PHPUnit boots one per case; the Rust kernel's `twig` service
//! and its compiled templates are the same for each), and the test fails
//! with the list of the cases that differ. The cases come from the
//! kits as the provider finds them, checked against the list recorded
//! from PHP (`tests/data/component_examples.json`, whose codes
//! `build.rs` compiles). The snapshots are upstream's
//! (`tests/data/snapshots`); `Dom\HTMLDocument`'s parser and serializer
//! (lexbor) are html5ever's here (the `scraper` crate): the WHATWG HTML
//! parsing and fragment serialization algorithms.
//!
//! Upstream: symfony/ux-toolkit tests/Functional/ComponentsRenderingTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps its kernel and the one-at-a-time lock until the test ends, when PHPUnit's tearDown() runs"
)]

use std::fmt::Write as _;
use std::fs;

use ego_tree::NodeRef;
use php_intl::Locale;
use php_pcre::Pcre;
use php_value::PhpArray;
use scraper::{Html, Node};
use serde_json::Value as Json;
use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::dependency_injection::service_objects::{
    KitContextRunnerObject, KitFactoryObject,
};
use symfony_ux_toolkit::kit::{Kit, KitSynchronizer};
use symfony_ux_toolkit::recipe::{RecipeSynchronizer, RecipeType};
use symfony_ux_toolkit::registry::LocalRegistry;

use crate::kernel_case::Case;
use crate::support::{create_local_kit, kits_dir};

const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Functional\\ComponentsRenderingTest";

/// `provideTestComponentRendering()`: `[name, kitName, recipeName, code]`.
fn provide_test_component_rendering() -> Vec<(String, String, String, String)> {
    let kit_synchronizer = KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer);
    let mut cases = Vec::new();
    for kit_name in LocalRegistry::get_available_kits_name().unwrap() {
        let mut kit = create_local_kit(&kit_name);
        kit_synchronizer.synchronize(&mut kit).unwrap();
        for recipe in kit.get_recipes(Some(RecipeType::Component)) {
            for (i, example) in recipe.get_examples().into_iter().enumerate() {
                cases.push((
                    format!("Kit {kit_name}, component {}, example #{i}", recipe.name),
                    kit_name.clone(),
                    recipe.name.clone(),
                    example.code,
                ));
            }
        }
    }
    cases
}

/// `assertNoDuplicateDataSlot($html)`: the tags with more than one
/// `data-slot`.
fn duplicate_data_slots(html: &str) -> Vec<String> {
    let attribute = r#"\s+([^\s"'>\/=]+)(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s"'=<>`]+))?"#;
    let tag =
        Pcre::new(format!("/<[a-zA-Z][\\w:-]*(?:{attribute})*+\\s*\\/?>/").as_bytes()).unwrap();
    let attribute = Pcre::new(format!("/{attribute}/").as_bytes()).unwrap();
    let html = html.as_bytes();
    tag.captures_all(html)
        .unwrap()
        .into_iter()
        .filter_map(|groups| groups.first().copied().flatten())
        .map(|(start, end)| &html[start..end])
        .filter(|tag| {
            attribute
                .captures_all(tag)
                .unwrap()
                .iter()
                .filter(|groups| {
                    groups
                        .get(1)
                        .copied()
                        .flatten()
                        .is_some_and(|(start, end)| &tag[start..end] == b"data-slot")
                })
                .count()
                >= 2
        })
        .map(|tag| String::from_utf8_lossy(tag).into_owned())
        .collect()
}

/// The snapshot driver's `serialize($data)`: the info comment, then
/// `trim($document->saveHtml())` of the document parsed with
/// `LIBXML_HTML_NOIMPLIED`.
fn serialize(kit: &Kit, recipe_name: &str, code: &str, rendered_code: &str) -> String {
    let recipe = kit.get_recipe(recipe_name, None).expect("the recipe");
    let info = format!(
        "<!--\n- Kit: {}\n- Component: {}\n- Code:\n```twig\n{}\n```\n- Rendered code (run \"php vendor/bin/phpunit -d --update-snapshots\" to update snapshots): -->",
        kit.manifest.name,
        recipe.manifest.name,
        code.trim_matches(['\0', '\t', '\n', '\x0B', '\r', ' '])
    );
    let document = Html::parse_fragment(rendered_code);
    let mut html = String::new();
    serialize_children(*document.root_element(), &mut html);
    format!(
        "{info}\n{}",
        html.trim_matches(['\0', '\t', '\n', '\x0B', '\r', ' '])
    )
}

/// The HTML namespace.
const HTML_NAMESPACE: &str = "http://www.w3.org/1999/xhtml";

/// The children of `node`, by the HTML fragment serialization algorithm
/// as lexbor (PHP 8.4's `Dom\HTMLDocument::saveHtml()`) has it: `<` and
/// `>` stay as they are in attribute values (html5ever's serializer
/// escapes them, as the 2025 change to the algorithm does).
fn serialize_children(node: NodeRef<'_, Node>, out: &mut String) {
    let raw = node.value().as_element().is_some_and(|element| {
        &*element.name.ns == HTML_NAMESPACE
            && [
                "style",
                "script",
                "xmp",
                "iframe",
                "noembed",
                "noframes",
                "plaintext",
            ]
            .contains(&element.name())
    });
    for child in node.children() {
        match child.value() {
            Node::Element(element) => {
                let name = element.name();
                out.push('<');
                out.push_str(name);
                for (attribute, value) in &element.attrs {
                    out.push(' ');
                    match &*attribute.ns {
                        "http://www.w3.org/XML/1998/namespace" => out.push_str("xml:"),
                        "http://www.w3.org/2000/xmlns/" if &*attribute.local != "xmlns" => {
                            out.push_str("xmlns:");
                        }
                        "http://www.w3.org/1999/xlink" => out.push_str("xlink:"),
                        _ => {}
                    }
                    out.push_str(&attribute.local);
                    out.push_str("=\"");
                    escape(value, true, out);
                    out.push('"');
                }
                out.push('>');
                let void = &*element.name.ns == HTML_NAMESPACE
                    && [
                        "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr",
                        "img", "input", "keygen", "link", "meta", "param", "source", "track",
                        "wbr",
                    ]
                    .contains(&name);
                if !void {
                    serialize_children(child, out);
                    out.push_str("</");
                    out.push_str(name);
                    out.push('>');
                }
            }
            Node::Text(text) if raw => out.push_str(&text.text),
            Node::Text(text) => escape(&text.text, false, out),
            Node::Comment(comment) => {
                out.push_str("<!--");
                out.push_str(&comment.comment);
                out.push_str("-->");
            }
            Node::Doctype(doctype) => {
                out.push_str("<!DOCTYPE ");
                out.push_str(doctype.name());
                out.push('>');
            }
            _ => serialize_children(child, out),
        }
    }
}

/// "Escaping a string": `&`, U+00A0, and `"` in an attribute value, or
/// `<` and `>` in text.
fn escape(text: &str, attribute: bool, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            '"' if attribute => out.push_str("&quot;"),
            '<' if !attribute => out.push_str("&lt;"),
            '>' if !attribute => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
}

/// The snapshot file of the data set `name`
/// (`ComponentsRenderingTest__testComponentRendering with data set <name>__1.html`,
/// spatie's name without `#`).
fn snapshot(name: &str) -> String {
    let path = format!(
        "{}/tests/data/snapshots/ComponentsRenderingTest__testComponentRendering with data set {}__1.html",
        env!("CARGO_MANIFEST_DIR"),
        name.replace('#', "")
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn testComponentRendering() {
    let cases = provide_test_component_rendering();
    let recorded: Json =
        serde_json::from_str(include_str!("../data/component_examples.json")).unwrap();
    let recorded: Vec<(String, String, String, String)> = recorded["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let text = |i: usize| case[i].as_str().unwrap().to_owned();
            (text(0), text(1), text(2), text(3))
        })
        .collect();
    assert_eq!(recorded, cases, "the data provider's cases");

    let initial_default_locale = Locale::get_default();
    // No request is pushed here, so "format_date" falls back to the
    // default locale.
    Locale::set_default("en");

    let case = Case::new(CLASS);
    let twig = case.twig().environment().unwrap();
    let kit_context_runner =
        KitContextRunnerObject::runner(&case.get("ux_toolkit.kit.kit_context_runner")).unwrap();
    let kit_factory =
        KitFactoryObject::of(&case.get("ux_toolkit.kit.kit_factory")).expect("a KitFactory");

    let mut failures = String::new();
    for (name, kit_name, recipe_name, code) in &cases {
        let kit = kit_factory
            .create_kit_from_absolute_path(&format!("{}/{kit_name}", kits_dir()))
            .unwrap();
        let rendered_code = twig
            .create_template(code.as_bytes(), None)
            .and_then(|template| {
                kit_context_runner.run_for_kit(
                    &kit,
                    |_| template.render(&twig, PhpArray::new()),
                    None,
                )
            });
        let rendered_code = match rendered_code {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) => {
                writeln!(failures, "{name}: {e}").unwrap();
                continue;
            }
        };
        for tag in duplicate_data_slots(&rendered_code) {
            writeln!(
                failures,
                "{name}: The browser only keeps the first \"data-slot\" of \"{tag}\"."
            )
            .unwrap();
        }
        let serialized = serialize(&kit, recipe_name, code, &rendered_code);
        if serialized != snapshot(name) {
            writeln!(failures, "{name}: differs from its snapshot").unwrap();
        }
    }

    Locale::set_default(&initial_default_locale);
    assert!(failures.is_empty(), "{failures}");
}
