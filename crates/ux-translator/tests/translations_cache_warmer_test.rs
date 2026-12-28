//! Port of tests/CacheWarmer/TranslationsCacheWarmerTest.php. Upstream's
//! mock of `TranslationsDumper` is a double that records its calls, and
//! its `Symfony\Component\Translation\TranslatorBag` (which symfony-rs
//! does not port) a bag of catalogues with the same `addCatalogue()` and
//! `getCatalogues()`.
//!
//! Upstream: symfony/ux-translator tests/CacheWarmer/TranslationsCacheWarmerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the warmer takes its translator and dumper as shared services (Arc)"
)]

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, PhpString, Thrown, Value, php_array};
use symfony_translation::data_collector_translator::TranslatorBag;
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_translation_contracts::TranslatorInterface;
use symfony_ux_translator::cache_warmer::translations_cache_warmer::{
    DumpTranslations, TranslationsCacheWarmer, WarmUp as _,
};
use symfony_ux_translator::error::Error;
use symfony_ux_translator::translations_dumper::DumpOptions;

/// One `dump()` call: the catalogues' locales and messages, the dump
/// directory and the options.
type DumpCall = (Vec<(String, PhpArray)>, String, String);

/// The mock: records each `dump()` call.
#[derive(Default)]
struct RecordingDumper {
    calls: Mutex<Vec<DumpCall>>,
}

/// A catalogue as the call records it.
fn described(catalogue: &MessageCatalogue) -> (String, PhpArray) {
    (
        catalogue.get_locale().to_string_lossy().into_owned(),
        catalogue.all(None),
    )
}

impl DumpTranslations for RecordingDumper {
    fn dump(
        &self,
        catalogues: &[MessageCatalogue],
        dump_dir: &str,
        options: &DumpOptions,
    ) -> Result<(), Error> {
        self.calls.lock().unwrap().push((
            catalogues.iter().map(described).collect(),
            dump_dir.to_owned(),
            format!("{options:?}"),
        ));
        Ok(())
    }
}

/// `Symfony\Component\Translation\TranslatorBag`: catalogues by
/// locale, in the order they were added.
#[derive(Default)]
struct ComponentTranslatorBag {
    catalogues: Mutex<Vec<MessageCatalogue>>,
}

impl ComponentTranslatorBag {
    /// `addCatalogue($catalogue)`: adds to the locale's catalogue, or
    /// makes one.
    fn add_catalogue(&self, catalogue: &MessageCatalogue) {
        let mut catalogues = self.catalogues.lock().unwrap();
        let locale = catalogue.get_locale();
        if let Some(existing) = catalogues.iter().find(|c| c.get_locale() == locale) {
            existing.add_catalogue(catalogue).unwrap();
        } else {
            let copy = MessageCatalogue::new(locale, PhpArray::new());
            copy.add_catalogue(catalogue).unwrap();
            catalogues.push(copy);
        }
    }
}

impl TranslatorInterface for ComponentTranslatorBag {
    fn trans(
        &self,
        id: Option<&[u8]>,
        _parameters: &PhpArray,
        _domain: Option<&str>,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        Ok(PhpString::from(id.unwrap_or_default()))
    }

    fn get_locale(&self) -> String {
        String::new()
    }
}

impl TranslatorBag for ComponentTranslatorBag {
    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Thrown> {
        let locale = locale.unwrap_or_default();
        Ok(self
            .catalogues
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.get_locale().as_bytes() == locale.as_bytes())
            .cloned()
            .unwrap_or_else(|| MessageCatalogue::new(locale, PhpArray::new())))
    }

    fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        self.catalogues.lock().unwrap().clone()
    }

    fn set_locale(&self, _locale: &str) -> Result<(), Thrown> {
        Ok(())
    }
}

#[test]
fn test() {
    let cache_dir = tempfile::NamedTempFile::new().unwrap();
    let translator_bag = Arc::new(ComponentTranslatorBag::default());
    translator_bag.add_catalogue(&MessageCatalogue::new(
        "en",
        php_array!["messages" => Value::Array(php_array!["foo" => "bar"])],
    ));

    let dump_dir = "/tmp/translations".to_owned();
    let options = DumpOptions {
        dump_type_script: true,
        included_domains: Vec::new(),
        excluded_domains: Vec::new(),
        keys_patterns: Vec::new(),
        default_locale: "fr".to_owned(),
    };

    let translations_dumper_mock = Arc::new(RecordingDumper::default());

    let translations_cache_warmer = TranslationsCacheWarmer::new(
        Arc::clone(&translator_bag) as Arc<dyn TranslatorBag>,
        Arc::clone(&translations_dumper_mock) as Arc<dyn DumpTranslations>,
        dump_dir.clone(),
        options.clone(),
    );

    translations_cache_warmer
        .warm_up(cache_dir.path().to_str().unwrap(), None)
        .unwrap();

    // expects($this->once())->method('dump')->with(...)
    assert_eq!(
        vec![(
            TranslatorBag::get_catalogues(&*translator_bag)
                .iter()
                .map(described)
                .collect(),
            dump_dir,
            format!("{options:?}"),
        )],
        *translations_dumper_mock.calls.lock().unwrap(),
    );
}
