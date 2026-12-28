//! Port of `TemplateCacheWarmer`.
//!
//! It writes the map of
//! `hash('xxh128', $template.$secret)` to each template name, sorted by
//! name, and the map from each name to its hash, to a `PhpArrayAdapter`
//! file that `TemplateMap` reads.
//!
//! The `\IteratorAggregate` of template names is a function that gives
//! them, called on each warm-up. Like twig-bundle's warmer in symfony-rs,
//! `CacheWarmerInterface` is the methods `warm_up()` and `is_optional()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Twig/TemplateCacheWarmer.php

use std::fmt;

use php_value::ops::compare;
use php_value::{Key, PhpArray, Thrown, Value};
use symfony_cache::{NullAdapter, PhpArrayAdapter};

use super::template_map::cache_items;

/// What gives the template names (`$templateIterator`).
pub type TemplateIterator = Box<dyn Fn() -> Vec<String> + Send + Sync>;

/// `Symfony\UX\LiveComponent\Twig\TemplateCacheWarmer`.
pub struct TemplateCacheWarmer {
    template_iterator: TemplateIterator,
    cache_filename: String,
    secret: String,
}

impl fmt::Debug for TemplateCacheWarmer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TemplateCacheWarmer")
            .field("cache_filename", &self.cache_filename)
            .finish_non_exhaustive()
    }
}

/// The map: `hash('xxh128', $item.$secret)` to the template's name, sorted
/// by name.
pub(super) fn obscured_names(
    templates: impl IntoIterator<Item = String>,
    secret: &str,
) -> PhpArray {
    let mut map: Vec<(String, String)> = Vec::new();
    for item in templates {
        let hash = twox_hash::XxHash3_128::oneshot(format!("{item}{secret}").as_bytes());
        let key = format!("{hash:032x}");
        // $map[$hash] = $item: a key seen before keeps its place
        match map.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = item,
            None => map.push((key, item)),
        }
    }
    // asort($map): by value, stable
    map.sort_by(|(_, a), (_, b)| compare(&Value::from(a.as_str()), &Value::from(b.as_str())));
    let mut array = PhpArray::new();
    for (key, item) in map {
        array.insert(Key::from_bytes(key.as_bytes()), Value::from(item));
    }
    array
}

impl TemplateCacheWarmer {
    /// `TemplateCacheWarmer::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\LiveComponent\\Twig\\TemplateCacheWarmer";

    /// `new TemplateCacheWarmer($templateIterator, $cacheFilename,
    /// $secret)`.
    pub fn new(
        template_iterator: impl Fn() -> Vec<String> + Send + Sync + 'static,
        cache_filename: impl Into<String>,
        secret: impl Into<String>,
    ) -> Self {
        Self {
            template_iterator: Box::new(template_iterator),
            cache_filename: cache_filename.into(),
            secret: secret.into(),
        }
    }

    /// `warmUp($cacheDir, $buildDir)`: writes the map to
    /// `<buildDir ?? cacheDir>/<cacheFilename>`. Returns the classes to
    /// preload: none.
    ///
    /// The separator is `/` where upstream has `DIRECTORY_SEPARATOR`:
    /// `PhpArrayAdapter` keeps the values it read by file name, and
    /// `TemplateMap` reads the file with `/`.
    pub fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Vec<String>, Thrown> {
        let array = obscured_names((self.template_iterator)(), &self.secret);

        let cache_file = format!("{}/{}", build_dir.unwrap_or(cache_dir), self.cache_filename);
        PhpArrayAdapter::create(cache_file, NullAdapter::new())
            .warm_up(&cache_items(array))
            .map_err(|e| super::thrown(&e))
    }

    /// `isOptional()`.
    #[expect(clippy::unused_self, reason = "an interface method of the PHP class")]
    pub const fn is_optional(&self) -> bool {
        false
    }
}
