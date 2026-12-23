//! Port of `TemplateMap`: the map of obscured names to template names
//! that `TemplateCacheWarmer` writes, read from its `PhpArrayAdapter`
//! file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Twig/TemplateMap.php

use php_value::ops::to_string;
use php_value::{Key, PhpArray, Thrown, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache::{NullAdapter, PhpArrayAdapter};

use super::template_cache_warmer::obscured_names;

/// `Symfony\UX\LiveComponent\Twig\TemplateMap`.
#[derive(Debug, Clone)]
pub struct TemplateMap {
    /// `array<string, string>`: obscured name => template name.
    map: PhpArray,
}

impl TemplateMap {
    /// `TemplateMap::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\LiveComponent\\Twig\\TemplateMap";

    /// `new TemplateMap($cacheFile)`: the `map` item of the file. A file
    /// without it is PHP's `TypeError` on the typed property.
    pub fn new(cache_file: &str) -> Result<Self, Thrown> {
        let item = PhpArrayAdapter::create(cache_file, NullAdapter::new())
            .get_item(b"map")
            .map_err(|e| super::thrown(&e))?;
        match item.get() {
            Value::Array(map) => Ok(Self { map }),
            other => Err(Thrown::new(
                "TypeError",
                format!(
                    "Cannot assign {} to property {}::$map of type array",
                    other.debug_type(),
                    Self::CLASS
                ),
                0,
            )),
        }
    }

    /// The map that [`TemplateCacheWarmer`](super::TemplateCacheWarmer)
    /// writes for `templates`, without its file: for a program that has
    /// its templates built in. Not upstream's.
    #[must_use]
    pub fn of_templates(templates: impl IntoIterator<Item = String>, secret: &str) -> Self {
        Self {
            map: obscured_names(templates, secret),
        }
    }

    /// `resolve($obscuredName)`: the template name.
    pub fn resolve(&self, obscured_name: &str) -> Result<String, Thrown> {
        match self.map.get(&obscured_name.into()) {
            Some(Value::Null) | None => Err(Thrown::new(
                "RuntimeException",
                format!(
                    "Cannot find a template matching \"{obscured_name}\". Cache may be corrupt."
                ),
                0,
            )),
            Some(name) => Ok(to_string(name)?.to_string_lossy().into_owned()),
        }
    }

    /// `obscuredName($templateName)`: the first key whose value is the
    /// template name (`array_search(..., true)`).
    pub fn obscured_name(&self, template_name: &str) -> Result<String, Thrown> {
        let wanted = Value::from(template_name);
        self.map
            .iter()
            .find(|(_, value)| value.identical(&wanted))
            .map(|(key, _)| match key {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            })
            .ok_or_else(|| {
                Thrown::new(
                    "RuntimeException",
                    format!(
                        "Cannot find a match for template \"{template_name}\". Cache may be corrupt."
                    ),
                    0,
                )
            })
    }
}
