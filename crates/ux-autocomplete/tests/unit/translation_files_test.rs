//! Port of `TranslationFilesTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Unit/TranslationFilesTest.php

use std::fs;
use std::path::PathBuf;

use php_dom::{Document, LoadOptions, load_xml};
use php_pcre::Pcre;
use rstest::rstest;
use symfony_translation::{LoaderInterface as _, XliffFileLoader, XliffUtils};
use symfony_ux_autocomplete::autocomplete_bundle::{AutocompleteBundle, DIR};

fn load(file_path: &PathBuf) -> Document {
    let source = fs::read(file_path).unwrap();
    load_xml(&source, LoadOptions::default())
        .expect("loads")
        .document
        .expect("a document")
}

#[rstest]
fn testTranslationFileIsValid(#[files("translations/*.xlf")] file_path: PathBuf) {
    let errors = XliffUtils::validate_schema(&load(&file_path))
        .unwrap()
        .unwrap();

    assert!(errors.is_empty(), "{errors:?}");
}

/// `getPlaceholders($message)`.
fn get_placeholders(message: &str) -> Vec<String> {
    let pattern = Pcre::new(br"/%\w+%/").unwrap();
    let mut placeholders = Vec::new();
    let mut offset = 0;
    while let Some(groups) = pattern.captures_from(message.as_bytes(), offset).unwrap() {
        let (start, end) = groups[0].unwrap();
        placeholders.push(message[start..end].to_owned());
        offset = end;
    }
    placeholders.sort_unstable();
    placeholders
}

#[rstest]
fn testTargetsKeepTheirSourcePlaceholders(#[files("translations/*.xlf")] file_path: PathBuf) {
    let document = load(&file_path);
    let text = |parent, name| {
        let nodes = document.get_elements_by_tag_name(parent, name);
        document.text_content(nodes[0])
    };

    for unit in document.get_elements_by_tag_name(document.root(), "trans-unit") {
        assert_eq!(
            get_placeholders(&text(unit, "source")),
            get_placeholders(&text(unit, "target")),
        );
    }
}

/// The files that the bundle embeds are read as those of a vendor
/// directory.
#[test]
fn the_embedded_translations_are_loaded() {
    drop(AutocompleteBundle::new());

    let file = format!("vendor://{DIR}/translations/AutocompleteBundle.nl.xlf");
    let catalogue = XliffFileLoader::default()
        .load(file.as_bytes(), b"nl", b"AutocompleteBundle")
        .unwrap();

    assert_eq!(
        "Geen resultaten gevonden…",
        catalogue
            .get(b"No results found", b"AutocompleteBundle")
            .to_string_lossy()
    );
}
