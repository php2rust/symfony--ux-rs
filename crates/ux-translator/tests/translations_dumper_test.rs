//! Port of symfony/ux-translator tests/TranslationsDumperTest.php.
//!
//! Each case dumps the catalogues of the recording
//! (`tests/data/translations_dumper.json`, `scripts/record.sh
//! translator-dumper`) with its options, and the port writes the files
//! that PHP writes, byte for byte, or throws what PHP throws. That covers
//! upstream's assertions on the files (the recording ran upstream's
//! `TranslationsDumper` on upstream's data sets).
//!
//! Upstream: symfony/ux-translator tests/TranslationsDumperTest.php

use std::fs;
use std::sync::{Arc, LazyLock};

use php_value::{Key, PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use serde_json::{Value as Json, json};
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_translation::{ArrayLoader, Translator};
use symfony_ux_translator::error::Error;
use symfony_ux_translator::translations_dumper::{DumpOptions, TranslationsDumper};

/// The recording.
static RECORDED: LazyLock<Vec<Json>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/translations_dumper.json")).expect("recording")
});

/// The recorded case `name`.
fn recorded(name: &str) -> &'static Json {
    RECORDED
        .iter()
        .find(|case| case["name"] == name)
        .expect("a recorded case")
}

/// A dump directory of its own, removed at the end of the test.
#[fixture]
fn dump_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("a temp dir")
}

/// A PHP array key from JSON.
fn key(value: &Json) -> Key {
    value.as_i64().map_or_else(
        || Key::from(value.as_str().expect("a string key")),
        Key::Int,
    )
}

/// A PHP array from `[key, value]` pairs (`value` is a string or more
/// pairs).
fn pairs_array(pairs: &Json) -> PhpArray {
    let mut array = PhpArray::new();
    for pair in pairs.as_array().expect("pairs") {
        let value = match &pair[1] {
            Json::String(string) => Value::string(string.as_str()),
            nested => Value::Array(pairs_array(nested)),
        };
        array.insert(key(&pair[0]), value);
    }
    array
}

/// The recorded catalogues.
fn catalogues(case: &Json) -> Vec<MessageCatalogue> {
    case["catalogues"]
        .as_array()
        .expect("catalogues")
        .iter()
        .map(|catalogue| {
            MessageCatalogue::new(
                catalogue["locale"].as_str().expect("locale"),
                pairs_array(&catalogue["messages"]),
            )
        })
        .collect()
}

/// The recorded `dump()` options.
fn options(case: &Json) -> DumpOptions {
    let strings = |name: &str| {
        case["options"][name]
            .as_array()
            .map_or_else(Vec::new, |values| {
                values
                    .iter()
                    .map(|v| v.as_str().expect("a string").to_owned())
                    .collect()
            })
    };
    DumpOptions {
        dump_type_script: case["options"]["dumpTypeScript"].as_bool().unwrap_or(true),
        included_domains: strings("includedDomains"),
        excluded_domains: strings("excludedDomains"),
        keys_patterns: strings("keysPatterns"),
        ..DumpOptions::default()
    }
}

/// Dumps the catalogues in `dir`: the files as the recording has them,
/// or what is thrown.
fn dump(catalogues: &[MessageCatalogue], options: &DumpOptions, dir: &tempfile::TempDir) -> Json {
    let dump_dir = dir.path().join("translations");
    let dump_dir = dump_dir.to_str().expect("a UTF-8 path");
    match TranslationsDumper::default().dump(catalogues, dump_dir, options) {
        Ok(()) => {
            let file = |name: &str| {
                fs::read(format!("{dump_dir}/{name}"))
                    .ok()
                    .map(|bytes| String::from_utf8(bytes).expect("UTF-8 files"))
            };
            json!({"files": {"index.js": file("index.js"), "index.d.ts": file("index.d.ts")}})
        }
        Err(thrown) => json!({"thrown": {"class": thrown.class, "message": thrown.message}}),
    }
}

/// The recorded outcome.
fn outcome(case: &Json) -> Json {
    case.get("thrown").map_or_else(
        || json!({"files": case["files"]}),
        |thrown| json!({"thrown": thrown}),
    )
}

/// `testDump`, `testShouldNotDumpTypeScriptTypes`,
/// `testDumpTranslationIdentifier`, `testDumpWithExcludedDomains`,
/// `testDumpIncludedDomains`, `testSetBoth*Domains` and
/// `testDumpWithKeysPatterns`.
#[rstest]
#[case::dump("testDump")]
#[case::shouldnotdumptypescripttypes("testShouldNotDumpTypeScriptTypes")]
#[case::dumptranslationidentifier_ordinary("testDumpTranslationIdentifier ordinary")]
#[case::dumptranslationidentifier_quote("testDumpTranslationIdentifier quote")]
#[case::dumptranslationidentifier_backslash("testDumpTranslationIdentifier backslash")]
#[case::dumptranslationidentifier_injection("testDumpTranslationIdentifier injection")]
#[case::dumptranslationidentifier_newline("testDumpTranslationIdentifier newline")]
#[case::dumptranslationidentifier_controls("testDumpTranslationIdentifier controls")]
#[case::dumptranslationidentifier_unicode("testDumpTranslationIdentifier unicode")]
#[case::dumptranslationidentifier_line_terminators(
    "testDumpTranslationIdentifier line terminators"
)]
#[case::dumptranslationidentifier_slash("testDumpTranslationIdentifier slash")]
#[case::dumptranslationidentifier_numeric("testDumpTranslationIdentifier numeric")]
#[case::dumpwithexcludeddomains("testDumpWithExcludedDomains")]
#[case::dumpincludeddomains("testDumpIncludedDomains")]
#[case::setbothincludedandexcludeddomains("testSetBothIncludedAndExcludedDomains")]
#[case::setbothexcludedandincludeddomains("testSetBothExcludedAndIncludedDomains")]
#[case::dumpwithkeyspatterns_included_patterns("testDumpWithKeysPatterns included patterns")]
#[case::dumpwithkeyspatterns_excluded_patterns("testDumpWithKeysPatterns excluded patterns")]
#[case::dumpwithkeyspatterns_mixed_patterns("testDumpWithKeysPatterns mixed patterns")]
#[case::dumpwithkeyspatterns_wildcard_patterns("testDumpWithKeysPatterns wildcard patterns")]
#[case::dumpwithkeyspatterns_empty_pattern_array("testDumpWithKeysPatterns empty pattern array")]
#[case::dumpwithkeyspatterns_empty_string_patterns(
    "testDumpWithKeysPatterns empty string patterns"
)]
#[case::dumpwithkeyspatterns_malformed_exclusion_pattern(
    "testDumpWithKeysPatterns malformed exclusion pattern"
)]
#[case::dumpwithkeyspatterns_patterns_with_special_regex_characters_in_key_names(
    "testDumpWithKeysPatterns patterns with special regex characters in key names"
)]
#[case::dumpwithkeyspatterns_pattern_matching_keys_starting_with_numeric(
    "testDumpWithKeysPatterns pattern matching keys starting with numeric"
)]
fn test_dump(#[case] name: &str, dump_dir: tempfile::TempDir) {
    let case = recorded(name);
    assert_eq!(
        dump(&catalogues(case), &options(case), &dump_dir),
        outcome(case)
    );
}

/// `testDumpTranslationIdentifierWithInvalidUtf8`: an id that is not
/// UTF-8 (`"caf\xE9"`).
#[rstest]
fn test_dump_translation_identifier_with_invalid_utf8(dump_dir: tempfile::TempDir) {
    let case = recorded("testDumpTranslationIdentifierWithInvalidUtf8");
    let mut messages = PhpArray::new();
    messages.insert(
        Key::from_bytes(b"caf\xE9"),
        Value::string("Translated message"),
    );
    let mut domains = PhpArray::new();
    domains.insert("messages", Value::Array(messages));
    assert_eq!(
        dump(
            &[MessageCatalogue::new("en", domains)],
            &DumpOptions::default(),
            &dump_dir
        ),
        outcome(case),
    );
}

/// `testDumpParentLocaleFallback`: the catalogues of a `Translator`.
#[rstest]
fn test_dump_parent_locale_fallback(dump_dir: tempfile::TempDir) {
    let case = recorded("testDumpParentLocaleFallback");
    let translator =
        Translator::new("de_AT", None, None, false, PhpArray::new()).expect("a translator");
    #[expect(
        clippy::disallowed_types,
        reason = "the translator's loaders are shared (Arc)"
    )]
    translator.add_loader("array", Arc::new(ArrayLoader));
    let resource = |message: &str| {
        let mut array = PhpArray::new();
        array.insert("symfony.great", Value::string(message));
        Value::Array(array)
    };
    translator
        .add_resource("array", resource("Symfony ist großartig!"), "de", None)
        .expect("a resource");
    translator
        .add_resource("array", resource("Symfony ist leiwand!"), "de_AT", None)
        .expect("a resource");
    let catalogues = [
        translator.get_catalogue(Some("de_AT")).expect("de_AT"),
        translator.get_catalogue(Some("de")).expect("de"),
    ];
    assert_eq!(
        dump(&catalogues, &DumpOptions::default(), &dump_dir),
        outcome(case)
    );
}

/// More cases: the port writes or throws what PHP does.
#[rstest]
#[case::invalid_intl_message("invalid intl message")]
#[case::invalid_regex_pattern("invalid regex pattern")]
#[case::star_pattern("star pattern")]
#[case::trimmed_and_duplicate_patterns("trimmed and duplicate patterns")]
#[case::numeric_ids_and_locales("numeric ids and locales")]
#[case::same_id_in_two_domains_and_locales("same id in two domains and locales")]
fn the_dump_is_the_one_php_writes(#[case] name: &str, dump_dir: tempfile::TempDir) {
    let case = recorded(name);
    assert_eq!(
        dump(&catalogues(case), &options(case), &dump_dir),
        outcome(case)
    );
}

/// A catalogue of one domain.
fn catalogue(locale: &str, domain: &str, id: &str, message: &str) -> MessageCatalogue {
    MessageCatalogue::new(locale, php_array![domain => php_array![id => message]])
}

/// The two catalogues of `testDump` (`getMessageCatalogues()`).
#[fixture]
fn message_catalogues() -> Vec<MessageCatalogue> {
    catalogues(recorded("testDump"))
}

/// The dump directory: what a test reads there after `dump()`.
struct Dumped(tempfile::TempDir);

impl Dumped {
    /// `$translationsDumper->dump(...)`.
    fn dump(&self, catalogues: &[MessageCatalogue], options: &DumpOptions) -> Result<(), Error> {
        TranslationsDumper::default().dump(
            catalogues,
            self.0.path().to_str().expect("a UTF-8 path"),
            options,
        )
    }

    /// `file_get_contents()`, or `None` when the file does not exist.
    fn file(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.0.path().join(name)).ok()
    }
}

/// A dump directory of its own.
#[fixture]
fn dumped(dump_dir: tempfile::TempDir) -> Dumped {
    Dumped(dump_dir)
}

/// `defaultLocale: $locale`.
fn default_locale(locale: &str) -> DumpOptions {
    DumpOptions {
        default_locale: locale.to_owned(),
        ..DumpOptions::default()
    }
}

#[rstest]
fn testDumpDefaultLocale(dumped: Dumped, message_catalogues: Vec<MessageCatalogue>) {
    dumped
        .dump(&message_catalogues, &default_locale("fr_FR"))
        .unwrap();

    assert!(
        dumped
            .file("index.js")
            .unwrap()
            .contains("\nexport const defaultLocale = \"fr_FR\";\n")
    );
    assert!(
        dumped
            .file("index.d.ts")
            .unwrap()
            .contains("\nexport declare const defaultLocale: LocaleType;\n")
    );
}

#[rstest]
fn testDumpDefaultLocaleWithoutTypeScript(
    dumped: Dumped,
    message_catalogues: Vec<MessageCatalogue>,
) {
    let options = DumpOptions {
        dump_type_script: false,
        ..default_locale("fr")
    };
    dumped.dump(&message_catalogues, &options).unwrap();

    assert!(
        dumped
            .file("index.js")
            .unwrap()
            .contains("\nexport const defaultLocale = \"fr\";\n")
    );
    assert_eq!(None, dumped.file("index.d.ts"));
}

#[rstest]
fn testDumpOneFilePerLocale(dumped: Dumped) {
    let translator =
        Translator::new("de_AT", None, None, false, PhpArray::new()).expect("a translator");
    translator.set_fallback_locales(&["en"]).unwrap();
    #[expect(
        clippy::disallowed_types,
        reason = "the translator's loaders are shared (Arc)"
    )]
    translator.add_loader("array", Arc::new(ArrayLoader));
    let resources = [
        (
            php_array![
                "symfony.great" => "Symfony is awesome!",
                "symfony.what" => "Symfony is %what%!",
                "english.only" => "English only",
            ],
            "en",
            None,
        ),
        (
            php_array!["apples.count" => "{count, plural, one {# apple} other {# apples}}"],
            "en",
            Some("messages+intl-icu"),
        ),
        (
            php_array![
                "symfony.great" => "Symfony ist großartig!",
                "symfony.what" => "Symfony ist %what%!",
                "german.only" => "Nur Deutsch",
            ],
            "de",
            None,
        ),
        (
            php_array!["symfony.great" => "Symfony ist leiwand!"],
            "de_AT",
            None,
        ),
    ];
    for (messages, locale, domain) in resources {
        translator
            .add_resource("array", Value::Array(messages), locale, domain)
            .unwrap();
    }

    let catalogues =
        ["de_AT", "de", "en"].map(|locale| translator.get_catalogue(Some(locale)).unwrap());
    dumped.dump(&catalogues, &default_locale("en")).unwrap();

    assert_eq!(
        Some(include_str!("data/locales/de_AT.js")),
        dumped.file("locales/de_AT.js").as_deref()
    );
    assert_eq!(
        Some(include_str!("data/locales/en.js")),
        dumped.file("locales/en.js").as_deref()
    );
    assert!(dumped.file("locales/de.js").is_some());
    assert_eq!(
        Some(include_str!("data/locales/de_AT.d.ts")),
        dumped.file("locales/de_AT.d.ts").as_deref()
    );
}

#[rstest]
fn testDumpLocalesLoader(dumped: Dumped) {
    let catalogues = [
        catalogue("en", "messages", "symfony.great", "Symfony is awesome!"),
        catalogue("fr_FR", "messages", "symfony.great", "Symfony est génial !"),
    ];
    dumped.dump(&catalogues, &default_locale("fr_FR")).unwrap();

    assert_eq!(
        Some(include_str!("data/locales/loader.js")),
        dumped.file("loader.js").as_deref()
    );
    assert_eq!(
        Some(include_str!("data/locales/loader.d.ts")),
        dumped.file("loader.d.ts").as_deref()
    );
}

#[rstest]
fn testDumpLocalesWithoutTypeScript(dumped: Dumped) {
    let catalogues = [catalogue(
        "en",
        "messages",
        "symfony.great",
        "Symfony is awesome!",
    )];
    dumped.dump(&catalogues, &DumpOptions::default()).unwrap();

    let options = DumpOptions {
        dump_type_script: false,
        ..DumpOptions::default()
    };
    dumped.dump(&catalogues, &options).unwrap();

    assert!(dumped.file("loader.js").is_some());
    assert!(dumped.file("locales/en.js").is_some());
    assert_eq!(None, dumped.file("loader.d.ts"));
    assert_eq!(None, dumped.file("locales/en.d.ts"));
}

#[rstest]
fn testDumpRemovesTheFilesOfLocalesNoLongerDumped(
    dumped: Dumped,
    message_catalogues: Vec<MessageCatalogue>,
) {
    dumped
        .dump(&message_catalogues, &DumpOptions::default())
        .unwrap();
    assert!(dumped.file("locales/fr.js").is_some());

    let catalogues = [catalogue(
        "en",
        "messages",
        "symfony.great",
        "Symfony is awesome!",
    )];
    dumped.dump(&catalogues, &DumpOptions::default()).unwrap();

    assert!(dumped.file("locales/en.js").is_some());
    assert_eq!(None, dumped.file("locales/fr.js"));
}

#[rstest]
fn testDumpTypesTheParametersOfTheLastLocale(dumped: Dumped) {
    let id = "mixed.parameters";
    let catalogues = [
        catalogue("en", "messages", id, "Hello %who%!"),
        catalogue("fr", "messages", id, "Bonjour %qui%, %count% messages"),
    ];
    dumped.dump(&catalogues, &DumpOptions::default()).unwrap();

    assert!(dumped.file("index.d.ts").unwrap().contains(
        "\"mixed.parameters\": Message<{ 'messages': { parameters: { '%qui%': string, '%count%': number } } }, 'en'|'fr'>;"
    ));
}

#[rstest]
fn testDumpFailsOnAnInvalidIntlMessageOfAnyLocale(dumped: Dumped) {
    let domain = "messages+intl-icu";
    let catalogues = [
        catalogue("en", domain, "broken", "{count, plural, one {#}"),
        catalogue(
            "fr",
            domain,
            "broken",
            "{count, plural, one {# élément} other {# éléments}}",
        ),
    ];
    let error = dumped
        .dump(&catalogues, &DumpOptions::default())
        .unwrap_err();

    assert_eq!(
        (
            "Exception",
            "Error while extracting parameters from message \"{count, plural, one {#}\" in domain \"messages+intl-icu\" and locale \"en\"."
        ),
        (error.class.as_str(), error.message.as_str())
    );
}
