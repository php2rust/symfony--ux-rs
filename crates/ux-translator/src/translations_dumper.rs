//! Port of `Symfony\UX\Translator\TranslationsDumper`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/TranslationsDumper.php

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;

use php_pcre::{Pcre, preg_quote};
use php_value::json::{
    EncodeFailure, JSON_INVALID_UTF8_SUBSTITUTE, JSON_THROW_ON_ERROR, JSON_UNESCAPED_SLASHES,
    JSON_UNESCAPED_UNICODE, encode,
};
use php_value::{Key, PhpArray, Value};
use symfony_filesystem::Filesystem;
use symfony_translation::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};

use crate::error::Error;
use crate::message_parameters::extractor::ExtractorInterface;
use crate::message_parameters::extractor::intl_message_parameters_extractor::IntlMessageParametersExtractor;
use crate::message_parameters::extractor::message_parameters_extractor::MessageParametersExtractor;
use crate::message_parameters::printer::type_script_message_parameters_printer::TypeScriptMessageParametersPrinter;

/// `TranslationsDumper::class`.
pub const CLASS: &str = "Symfony\\UX\\Translator\\TranslationsDumper";

/// The start of `index.js` (the locale fallbacks go in the `%s`).
const INDEX_JS_HEAD: &str = include_str!("translations_dumper/index.js.head");
/// The start of `index.d.ts`.
const INDEX_DTS_HEAD: &str = include_str!("translations_dumper/index.d.ts.head");

/// The arguments of `dump()` after `$catalogues` and `$dumpDir`, with
/// upstream's defaults.
#[derive(Debug, Clone)]
pub struct DumpOptions {
    /// `$dumpTypeScript` (default `true`).
    pub dump_type_script: bool,
    /// `$includedDomains`.
    pub included_domains: Vec<String>,
    /// `$excludedDomains`.
    pub excluded_domains: Vec<String>,
    /// `$keysPatterns`.
    pub keys_patterns: Vec<String>,
}

impl Default for DumpOptions {
    fn default() -> Self {
        Self {
            dump_type_script: true,
            included_domains: Vec::new(),
            excluded_domains: Vec::new(),
            keys_patterns: Vec::new(),
        }
    }
}

/// `class TranslationsDumper` (`@final`): writes `index.js` and
/// `index.d.ts` of the translations.
#[derive(Debug, Clone, Default)]
pub struct TranslationsDumper {
    message_parameters_extractor: MessageParametersExtractor,
    intl_message_parameters_extractor: IntlMessageParametersExtractor,
    type_script_message_parameters_printer: TypeScriptMessageParametersPrinter,
    filesystem: Filesystem,
}

/// `json_encode($value, $flags)` with `JSON_THROW_ON_ERROR`.
fn json_encode(value: &Value, flags: i64) -> Result<String, Error> {
    match encode(value, flags | JSON_THROW_ON_ERROR, 512) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
        Err(EncodeFailure::Json { error, .. }) => {
            Err(Error::new("JsonException", error.message().to_owned()))
        }
        Err(EncodeFailure::Thrown(thrown)) => Err(Error::new(
            &thrown.class,
            String::from_utf8_lossy(thrown.message.as_bytes()).into_owned(),
        )),
    }
}

/// A filesystem error as what `Filesystem` throws.
fn filesystem_error(error: &symfony_filesystem::exception::Error) -> Error {
    Error::new(
        error.class().name(),
        String::from_utf8_lossy(error.message()).into_owned(),
    )
}

/// The bytes of a PHP array key.
fn key_bytes(key: &Key) -> Vec<u8> {
    key.bytes().into_owned()
}

impl TranslationsDumper {
    /// `new TranslationsDumper($messageParametersExtractor,
    /// $intlMessageParametersExtractor, $typeScriptMessageParametersPrinter,
    /// $filesystem)`.
    #[must_use]
    pub const fn new(
        message_parameters_extractor: MessageParametersExtractor,
        intl_message_parameters_extractor: IntlMessageParametersExtractor,
        type_script_message_parameters_printer: TypeScriptMessageParametersPrinter,
        filesystem: Filesystem,
    ) -> Self {
        Self {
            message_parameters_extractor,
            intl_message_parameters_extractor,
            type_script_message_parameters_printer,
            filesystem,
        }
    }

    /// `dump($catalogues, $dumpDir, ...)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when both included and excluded domains are set,
    /// `InvalidArgumentException` for keys patterns that make an invalid
    /// regex, `Exception` for a message whose parameters cannot be
    /// extracted, `JsonException`, and what `Filesystem` throws.
    pub fn dump(
        &self,
        catalogues: &[MessageCatalogue],
        dump_dir: &str,
        options: &DumpOptions,
    ) -> Result<(), Error> {
        if !options.included_domains.is_empty() && !options.excluded_domains.is_empty() {
            return Err(Error::new(
                "LogicException",
                "You cannot set both \"excluded_domains\" and \"included_domains\" at the same time."
                    .to_owned(),
            ));
        }

        let mut included_keys_patterns = Vec::new();
        let mut excluded_keys_patterns = Vec::new();
        for pattern in &options.keys_patterns {
            if let Some(excluded) = pattern.strip_prefix('!') {
                excluded_keys_patterns.push(excluded.to_owned());
            } else {
                included_keys_patterns.push(pattern.clone());
            }
        }

        let include_keys_regex = Self::build_pattern_regex(&included_keys_patterns)?;
        let exclude_keys_regex = Self::build_pattern_regex(&excluded_keys_patterns)?;

        self.filesystem
            .mkdir(dump_dir.as_bytes(), 0o777)
            .map_err(|e| filesystem_error(&e))?;
        let file_index_js = format!("{dump_dir}/index.js");
        let file_index_dts = format!("{dump_dir}/index.d.ts");
        for file in [&file_index_js, &file_index_dts] {
            self.filesystem
                .remove(&[file.as_bytes()])
                .map_err(|e| filesystem_error(&e))?;
        }

        let locale_fallbacks =
            json_encode(&Value::Array(Self::get_locale_fallbacks(catalogues)), 0)?;
        self.append_to_file(
            &file_index_js,
            INDEX_JS_HEAD
                .replacen("%s", &locale_fallbacks, 1)
                .as_bytes(),
        )?;

        if options.dump_type_script {
            self.append_to_file(&file_index_dts, INDEX_DTS_HEAD.as_bytes())?;
        }

        let mut additions = Vec::new();
        let mut typescript_additions = Vec::new();
        let translations = Self::get_translations(
            catalogues,
            &options.excluded_domains,
            &options.included_domains,
            include_keys_regex.as_ref(),
            exclude_keys_regex.as_ref(),
        );
        for (translation_id, translations_by_domain_and_locale) in translations.iter() {
            let translation_id = json_encode(
                &Value::string(key_bytes(translation_id)),
                JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE,
            )?;

            let mut wrapped = PhpArray::new();
            wrapped.insert("translations", translations_by_domain_and_locale.clone());
            additions.extend_from_slice(
                format!(
                    "    {translation_id}: {},\n",
                    json_encode(&Value::Array(wrapped), 0)?
                )
                .as_bytes(),
            );

            if options.dump_type_script {
                let Value::Array(by_domain) = translations_by_domain_and_locale else {
                    continue;
                };
                typescript_additions.extend_from_slice(
                    format!(
                        "    {translation_id}: {};\n",
                        self.get_translations_type_script_type_definition(by_domain)?
                    )
                    .as_bytes(),
                );
            }
        }

        additions.extend_from_slice(b"};\n");
        self.append_to_file(&file_index_js, &additions)?;
        if options.dump_type_script {
            typescript_additions.extend_from_slice(b"};\n");
            self.append_to_file(&file_index_dts, &typescript_additions)?;
        }

        Ok(())
    }

    /// `Filesystem::appendToFile($filename, $content)`: makes the
    /// directory, then appends (`FILE_APPEND | LOCK_EX`).
    fn append_to_file(&self, filename: &str, content: &[u8]) -> Result<(), Error> {
        if let Some(dir) = Path::new(filename).parent().and_then(Path::to_str) {
            if !dir.is_empty() && !Path::new(dir).is_dir() {
                self.filesystem
                    .mkdir(dir.as_bytes(), 0o777)
                    .map_err(|e| filesystem_error(&e))?;
            }
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(filename)
            .and_then(|mut file| file.write_all(content))
            .map_err(|e| {
                Error::new(
                    "Symfony\\Component\\Filesystem\\Exception\\IOException",
                    format!("Failed to write file \"{filename}\": {e}."),
                )
            })
    }

    /// `getTranslations()`: messages by id, then domain (with
    /// `+intl-icu` for ICU messages), then locale.
    fn get_translations(
        catalogues: &[MessageCatalogue],
        excluded_domains: &[String],
        included_domains: &[String],
        include_keys_regex: Option<&Pcre>,
        exclude_keys_regex: Option<&Pcre>,
    ) -> PhpArray {
        let mut translations = PhpArray::new();

        for catalogue in catalogues {
            let locale = catalogue.get_locale();
            for domain in catalogue.get_domains().values() {
                let Value::String(domain) = domain else {
                    continue;
                };
                let domain = domain.as_bytes();
                let listed = |domains: &[String]| domains.iter().any(|d| d.as_bytes() == domain);
                if listed(excluded_domains) {
                    continue;
                }
                if !included_domains.is_empty() && !listed(included_domains) {
                    continue;
                }
                for (id, message) in catalogue.all(Some(domain)).iter() {
                    let id_bytes = key_bytes(id);
                    // Filter by keys patterns (a match error is no match,
                    // as preg_match()'s false).
                    if exclude_keys_regex.is_some_and(|re| re.is_match(&id_bytes).unwrap_or(false))
                    {
                        continue;
                    }
                    if include_keys_regex.is_some_and(|re| !re.is_match(&id_bytes).unwrap_or(false))
                    {
                        continue;
                    }

                    let mut intl_domain = domain.to_vec();
                    intl_domain.extend_from_slice(INTL_DOMAIN_SUFFIX.as_bytes());
                    let real_domain = if catalogue.has(&id_bytes, &intl_domain) {
                        intl_domain
                    } else {
                        domain.to_vec()
                    };

                    let by_domain = translations
                        .get_mut(id)
                        .and_then(|value| match value {
                            Value::Array(array) => Some(array),
                            _ => None,
                        })
                        .map(std::mem::take)
                        .unwrap_or_default();
                    let mut by_domain = by_domain;
                    let domain_key = Key::from_bytes(&real_domain);
                    let mut by_locale = match by_domain.get(&domain_key) {
                        Some(Value::Array(array)) => array.clone(),
                        _ => PhpArray::new(),
                    };
                    by_locale.insert(Key::from_bytes(locale.as_bytes()), message.clone());
                    by_domain.insert(domain_key, Value::Array(by_locale));
                    translations.insert(id.clone(), Value::Array(by_domain));
                }
            }
        }

        translations
    }

    /// `getTranslationsTypeScriptTypeDefinition()`.
    fn get_translations_type_script_type_definition(
        &self,
        translations_by_domain_and_locale: &PhpArray,
    ) -> Result<String, Error> {
        let mut parameters_types: Vec<(Vec<u8>, String)> = Vec::new();
        let mut locales: Vec<Vec<u8>> = Vec::new();

        for (domain, translations_by_locale) in translations_by_domain_and_locale.iter() {
            let domain = key_bytes(domain);
            let Value::Array(translations_by_locale) = translations_by_locale else {
                continue;
            };
            for (locale, translation) in translations_by_locale.iter() {
                let locale = key_bytes(locale);
                let translation = match translation {
                    Value::String(string) => string.as_bytes().to_vec(),
                    other => other
                        .to_php_string()
                        .map(|s| s.as_bytes().to_vec())
                        .unwrap_or_default(),
                };
                let extractor: &dyn ExtractorInterface =
                    if domain.ends_with(INTL_DOMAIN_SUFFIX.as_bytes()) {
                        &self.intl_message_parameters_extractor
                    } else {
                        &self.message_parameters_extractor
                    };
                let parameters = extractor.extract(&translation).map_err(|e| {
                    Error::with_previous(
                        "Exception",
                        format!(
                            "Error while extracting parameters from message \"{}\" in domain \"{}\" and locale \"{}\".",
                            String::from_utf8_lossy(&translation),
                            String::from_utf8_lossy(&domain),
                            String::from_utf8_lossy(&locale),
                        ),
                        e,
                    )
                })?;

                let printed = self
                    .type_script_message_parameters_printer
                    .print(&parameters);
                if let Some(entry) = parameters_types.iter_mut().find(|(d, _)| *d == domain) {
                    entry.1 = printed;
                } else {
                    parameters_types.push((domain.clone(), printed));
                }
                locales.push(locale);
            }
        }

        let type_script_parameters_type: Vec<String> = parameters_types
            .iter()
            .map(|(domain, parameters_type)| {
                format!(
                    "'{}': {{ parameters: {parameters_type} }}",
                    String::from_utf8_lossy(domain)
                )
            })
            .collect();

        let mut unique_locales: Vec<&Vec<u8>> = Vec::new();
        for locale in &locales {
            if !unique_locales.contains(&locale) {
                unique_locales.push(locale);
            }
        }

        Ok(format!(
            "Message<{{ {} }}, {}>",
            type_script_parameters_type.join(", "),
            unique_locales
                .iter()
                .map(|locale| format!("'{}'", String::from_utf8_lossy(locale)))
                .collect::<Vec<_>>()
                .join("|"),
        ))
    }

    /// `getLocaleFallbacks()`: each catalogue's locale and its fallback
    /// catalogue's locale (`null` when none).
    fn get_locale_fallbacks(catalogues: &[MessageCatalogue]) -> PhpArray {
        let mut locales_fallbacks = PhpArray::new();

        for catalogue in catalogues {
            let fallback = catalogue
                .get_fallback_catalogue()
                .map_or(Value::Null, |fallback| Value::String(fallback.get_locale()));
            locales_fallbacks.insert(Key::from_bytes(catalogue.get_locale().as_bytes()), fallback);
        }

        locales_fallbacks
    }

    /// `buildPatternRegex($patterns)`: one regex for the `*` patterns,
    /// or `None` when there are none.
    fn build_pattern_regex(patterns: &[String]) -> Result<Option<Pcre>, Error> {
        if patterns.is_empty() {
            return Ok(None);
        }

        // Filter empty patterns and deduplicate
        let mut unique: Vec<&str> = Vec::new();
        for pattern in patterns {
            // trim(): " \n\r\t\v\0".
            let trimmed = pattern.trim_matches([' ', '\n', '\r', '\t', '\u{b}', '\0']);
            if !trimmed.is_empty() && !unique.contains(&trimmed) {
                unique.push(trimmed);
            }
        }

        if unique.is_empty() {
            return Ok(None);
        }

        // If a pattern is just '*', match everything
        if unique.contains(&"*") {
            return Pcre::new(b"/^.*$/")
                .map(Some)
                .map_err(|e| Error::new("InvalidArgumentException", e.to_string()));
        }

        let regex_patterns: Vec<Vec<u8>> = unique
            .iter()
            .map(|pattern| {
                let quoted = preg_quote(pattern.as_bytes(), Some(b'/'));
                replace_bytes(&quoted, b"\\*", b".*")
            })
            .collect();

        let mut compiled_regex = b"/^(?:".to_vec();
        compiled_regex.extend(regex_patterns.join(&b'|'));
        compiled_regex.extend_from_slice(b")$/");

        let invalid = |message: String| {
            Error::new(
                "InvalidArgumentException",
                format!(
                    "The patterns \"{}\" resulted in an invalid regex. Error \"{message}\".",
                    unique.join("\", \"")
                ),
            )
        };
        let regex = Pcre::new(&compiled_regex).map_err(|e| invalid(e.to_string()))?;
        regex.is_match(b"").map_err(|e| invalid(e.to_string()))?;

        Ok(Some(regex))
    }
}

/// `str_replace($search, $replace, $subject)` on bytes.
fn replace_bytes(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(at) = rest.windows(search.len()).position(|w| w == search) {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(replace);
        rest = &rest[at + search.len()..];
    }
    out.extend_from_slice(rest);
    out
}
