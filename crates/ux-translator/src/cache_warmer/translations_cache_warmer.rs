//! Port of `Symfony\UX\Translator\CacheWarmer\TranslationsCacheWarmer`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/CacheWarmer/TranslationsCacheWarmer.php

#![expect(
    clippy::disallowed_types,
    reason = "the translator and the dumper are services the warmer shares (Arc), as PHP shares objects"
)]

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use symfony_translation::data_collector_translator::TranslatorBag;
use symfony_translation::message_catalogue::MessageCatalogue;

use crate::error::Error;
use crate::translations_dumper::{DumpOptions, TranslationsDumper};

/// `TranslationsCacheWarmer::class`.
pub const CLASS: &str = "Symfony\\UX\\Translator\\CacheWarmer\\TranslationsCacheWarmer";

/// What the warmer calls on its `TranslationsDumper`: `dump()`.
pub trait DumpTranslations: Send + Sync {
    /// `dump($catalogues, $dumpDir, $dumpTypeScript, $includedDomains,
    /// $excludedDomains, $keysPatterns)`.
    ///
    /// # Errors
    ///
    /// What the dumper throws.
    fn dump(
        &self,
        catalogues: &[MessageCatalogue],
        dump_dir: &str,
        options: &DumpOptions,
    ) -> Result<(), Error>;
}

impl DumpTranslations for TranslationsDumper {
    fn dump(
        &self,
        catalogues: &[MessageCatalogue],
        dump_dir: &str,
        options: &DumpOptions,
    ) -> Result<(), Error> {
        Self::dump(self, catalogues, dump_dir, options)
    }
}

/// What `WarmCacheCommand` calls on its warmer: `warmUp()`.
pub trait WarmUp: Send + Sync {
    /// `warmUp($cacheDir, $buildDir)`: the files to preload.
    ///
    /// # Errors
    ///
    /// What the warm-up throws.
    fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Vec<String>, Error>;
}

/// `class TranslationsCacheWarmer implements CacheWarmerInterface`:
/// dumps the translator's catalogues.
pub struct TranslationsCacheWarmer {
    translator_bag: Arc<dyn TranslatorBag>,
    translations_dumper: Arc<dyn DumpTranslations>,
    dump_dir: String,
    options: DumpOptions,
}

impl fmt::Debug for TranslationsCacheWarmer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TranslationsCacheWarmer")
            .field("dump_dir", &self.dump_dir)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl TranslationsCacheWarmer {
    /// `new TranslationsCacheWarmer($translatorBag, $translationsDumper,
    /// $dumpDir, $dumpTypeScript, $includedDomains, $excludedDomains,
    /// $keysPatterns)`: the last four arguments are `options`.
    #[must_use]
    pub fn new(
        translator_bag: Arc<dyn TranslatorBag>,
        translations_dumper: Arc<dyn DumpTranslations>,
        dump_dir: String,
        options: DumpOptions,
    ) -> Self {
        Self {
            translator_bag,
            translations_dumper,
            dump_dir,
            options,
        }
    }

    /// `isOptional()`: optional once the translations are dumped.
    ///
    /// The dump directory is an `AssetMapper` path, which must exist as
    /// soon as the container is built.
    #[must_use]
    pub fn is_optional(&self) -> bool {
        Path::new(&self.dump_dir).is_dir()
    }
}

impl WarmUp for TranslationsCacheWarmer {
    fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Vec<String>, Error> {
        // getCatalogues() only returns the catalogues already loaded
        if let Some(warmed) = self.translator_bag.warm_up(cache_dir, build_dir) {
            warmed.map_err(|thrown| {
                Error::new(
                    &thrown.class,
                    String::from_utf8_lossy(thrown.message.as_bytes()).into_owned(),
                )
            })?;
        }

        self.translations_dumper.dump(
            &self.translator_bag.get_catalogues(),
            &self.dump_dir,
            &self.options,
        )?;

        // No need to preload anything
        Ok(Vec::new())
    }
}
