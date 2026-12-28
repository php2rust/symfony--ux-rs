//! Port of `TemplateMap`: the map of obscured names to template names
//! that `TemplateCacheWarmer` writes, read from its `PhpArrayAdapter`
//! file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Twig/TemplateMap.php

use php_value::ops::to_string;
use php_value::{Key, PhpArray, Thrown, Value, php_array};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache::{NullAdapter, PhpArrayAdapter};

use super::template_cache_warmer::obscured_names;

/// `Symfony\UX\LiveComponent\Twig\TemplateMap`.
#[derive(Debug, Clone)]
pub struct TemplateMap {
    /// `array<string, string>`: obscured name => template name.
    map: PhpArray,
    /// `array<string, string>`: template name => obscured name.
    obscured_names: PhpArray,
}

/// `array_flip($map)`.
fn array_flip(map: &PhpArray) -> PhpArray {
    let mut flipped = PhpArray::new();
    for (key, value) in map.iter() {
        if let Value::Int(_) | Value::String(_) = value
            && let Some(name) = value.to_php_string()
        {
            flipped.insert(Key::from_bytes(name.as_bytes()), key.to_value());
        }
    }
    flipped
}

/// `['map' => $map, 'obscured_names' => array_flip($map)]`, what
/// `TemplateCacheWarmer` writes.
pub(super) fn cache_items(map: PhpArray) -> PhpArray {
    let obscured_names = array_flip(&map);
    php_array!["map" => map, "obscured_names" => obscured_names]
}

impl TemplateMap {
    /// `TemplateMap::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\LiveComponent\\Twig\\TemplateMap";

    /// `new TemplateMap($cacheFile)`: the `map` and `obscured_names` items
    /// of the file. A file without the map is PHP's `TypeError` on the typed
    /// property; one that an older version warmed up only holds the map.
    pub fn new(cache_file: &str) -> Result<Self, Thrown> {
        let cache = PhpArrayAdapter::create(cache_file, NullAdapter::new());
        let item = |key: &str| {
            cache
                .get_item(key.as_bytes())
                .map(|item| item.get())
                .map_err(|e| super::thrown(&e))
        };
        let type_error = |property: &str, value: &Value| {
            Thrown::new(
                "TypeError",
                format!(
                    "Cannot assign {} to property {}::${property} of type array",
                    value.debug_type(),
                    Self::CLASS
                ),
                0,
            )
        };
        let map = match item("map")? {
            Value::Array(map) => map,
            other => return Err(type_error("map", &other)),
        };
        let obscured_names = match item("obscured_names")? {
            Value::Array(names) => names,
            Value::Null => array_flip(&map),
            other => return Err(type_error("obscuredNames", &other)),
        };
        Ok(Self {
            map,
            obscured_names,
        })
    }

    /// The map that [`TemplateCacheWarmer`](super::TemplateCacheWarmer)
    /// writes for `templates`, without its file: for a program that has
    /// its templates built in. Not upstream's.
    #[must_use]
    pub fn of_templates(templates: impl IntoIterator<Item = String>, secret: &str) -> Self {
        let map = obscured_names(templates, secret);
        let obscured_names = array_flip(&map);
        Self {
            map,
            obscured_names,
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

    /// `obscuredName($templateName)`.
    pub fn obscured_name(&self, template_name: &str) -> Result<String, Thrown> {
        match self
            .obscured_names
            .get(&Key::from_bytes(template_name.as_bytes()))
        {
            Some(Value::Null) | None => Err(Thrown::new(
                "RuntimeException",
                format!(
                    "Cannot find a match for template \"{template_name}\". Cache may be corrupt."
                ),
                0,
            )),
            Some(name) => Ok(to_string(name)?.to_string_lossy().into_owned()),
        }
    }
}
