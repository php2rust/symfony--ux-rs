//! Port of `TranslationCatalogTest`.
//!
//! Upstream: symfony/ux-upload tests/Documentation/TranslationCatalogTest.php

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rstest::rstest;
use symfony_translation::loader::{LoaderInterface as _, XliffFileLoader};
use symfony_ux_upload::ux_upload_bundle::TRANSLATIONS;

use crate::helpers::text;
use crate::test_kernel::DATA;

const DOMAIN: &str = "UXUploadBundle";

/// The messages of a catalogue.
fn messages(catalog: &Path, locale: &str) -> BTreeMap<String, String> {
    let catalogue = XliffFileLoader::new(Vec::new())
        .load(
            catalog.to_str().unwrap().as_bytes(),
            locale.as_bytes(),
            DOMAIN.as_bytes(),
        )
        .unwrap();
    let messages: BTreeMap<_, _> = catalogue
        .all(Some(DOMAIN.as_bytes()))
        .iter()
        .map(|(key, message)| (text(Some(&key.clone().into())), text(Some(message))))
        .collect();
    assert_ne!(messages.len(), 0);
    messages
}

#[rstest]
fn testCatalogUsesTheBundleDomainAndTheReferenceKeys(#[files("translations/*")] catalog: PathBuf) {
    let name = catalog.file_name().unwrap().to_str().unwrap();
    let locale = name
        .strip_prefix("UXUploadBundle.")
        .and_then(|name| name.strip_suffix(".xlf"))
        .expect("the file has the name of the domain");
    assert_eq!(locale.len(), 2);

    let reference = messages(&Path::new(TRANSLATIONS).join("UXUploadBundle.en.xlf"), "en");
    let messages = messages(&catalog, locale);
    assert!(messages.keys().eq(reference.keys()));
    // each trans-unit has another key
    let units = fs::read_to_string(&catalog).unwrap();
    assert_eq!(units.matches("<trans-unit").count(), messages.len());
    for (key, target) in &messages {
        assert!(key.starts_with("ux_upload."), "{key}");
        assert_ne!(target.trim(), "", "{key}");
    }

    // what PHP recorded (`scripts/record.sh upload-kernel`)
    let recorded = DATA["translations"][locale].as_object().unwrap();
    let recorded = recorded
        .iter()
        .map(|(key, message)| (key.as_str(), message.as_str().unwrap()));
    let recorded: BTreeMap<_, _> = recorded.collect();
    assert!(
        messages
            .iter()
            .map(|(key, message)| (key.as_str(), message.as_str()))
            .eq(recorded)
    );
}
