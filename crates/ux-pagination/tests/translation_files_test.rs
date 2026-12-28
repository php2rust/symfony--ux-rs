//! The bundle's translations are valid XLIFF and keep the placeholders of
//! their source, as `TranslationFilesTest` of symfony/ux-autocomplete
//! checks for that package.
//!
//! Upstream: none

use std::fs;
use std::path::PathBuf;

use php_dom::{Document, LoadOptions, load_xml};
use php_pcre::Pcre;
use rstest::rstest;
use symfony_finder::fs as wrapped;
use symfony_translation::XliffUtils;
use symfony_ux_pagination::ux_pagination_bundle::UxPaginationBundle;

fn load(file_path: &PathBuf) -> Document {
    let source = fs::read(file_path).unwrap();
    load_xml(&source, LoadOptions::default())
        .expect("loads")
        .document
        .expect("a document")
}

#[rstest]
fn a_translation_file_is_valid(#[files("translations/*.xlf")] file_path: PathBuf) {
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
    // a language has its own number of plural forms
    placeholders.dedup();
    placeholders
}

#[rstest]
fn targets_keep_their_source_placeholders(#[files("translations/*.xlf")] file_path: PathBuf) {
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

#[rstest]
fn the_bundle_embeds_a_translation_file(#[files("translations/*.xlf")] file_path: PathBuf) {
    let _ = UxPaginationBundle::bundle();
    let name = file_path.file_name().unwrap().to_str().unwrap();
    let url = format!("vendor://symfony/ux-pagination/translations/{name}");

    assert_eq!(
        fs::read(&file_path).unwrap(),
        wrapped::read(url.as_bytes()).unwrap()
    );
}
