//! Port of `Symfony\UX\Icons\IconRenderer` (internal): renders an icon of
//! the registry with the attribute cascade (default, icon set, suffix,
//! render-time attributes) and `aria-hidden`.
//!
//! Upstream: symfony/ux-icons src/IconRenderer.php

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use php_value::serialize::serialize;
use php_value::{Key, PhpArray, Value};

use crate::exception::Error;
use crate::icon::Icon;
use crate::icon_registry_interface::IconRegistryInterface;
use crate::icon_renderer_interface::IconRendererInterface;

/// `IconRenderer::MAX_RENDERED`.
const MAX_RENDERED: usize = 1000;

/// The configuration of an [`IconRenderer`], as the bundle's
/// configuration gives it.
#[derive(Debug, Clone, Default)]
pub struct IconRendererOptions {
    /// `$defaultIconAttributes`.
    pub default_icon_attributes: PhpArray,
    /// `$iconAliases`: alias to icon name.
    pub icon_aliases: PhpArray,
    /// `$iconSetsAttributes`: icon set prefix to attributes.
    pub icon_sets_attributes: PhpArray,
    /// `$iconSuffixAttributes`: icon set prefix to (suffix to
    /// attributes).
    pub icon_suffix_attributes: PhpArray,
}

/// `IconRenderer`.
pub struct IconRenderer {
    registry: Box<dyn IconRegistryInterface>,
    options: IconRendererOptions,
    /// `$rendered`: the markup of each icon and attributes rendered.
    rendered: Mutex<HashMap<Vec<u8>, String>>,
}

impl fmt::Debug for IconRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IconRenderer")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// `$array[$key] ?? []` for an array of arrays.
fn array_at(array: &PhpArray, key: &[u8]) -> PhpArray {
    match array.get(&Key::from_bytes(key)) {
        Some(Value::Array(inner)) => inner.clone(),
        _ => PhpArray::new(),
    }
}

/// `[...$a, ...$b]`: string keys of `$b` replace those of `$a`, integer
/// keys are renumbered.
fn spread(arrays: &[&PhpArray]) -> PhpArray {
    let mut merged = PhpArray::new();
    for array in arrays {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    // a fresh list has room for the next element
                    let _ = merged.push(value.clone());
                }
                Key::Str(_) => merged.insert(key.clone(), value.clone()),
            }
        }
    }
    merged
}

impl IconRenderer {
    /// `new IconRenderer($registry, $defaultIconAttributes, $iconAliases,
    /// $iconSetsAttributes, $iconSuffixAttributes)`.
    #[must_use]
    pub fn new(registry: Box<dyn IconRegistryInterface>, options: IconRendererOptions) -> Self {
        Self {
            registry,
            options,
            rendered: Mutex::new(HashMap::new()),
        }
    }

    /// `reset()`: forgets the rendered icons.
    pub fn reset(&self) {
        if let Ok(mut rendered) = self.rendered.lock() {
            rendered.clear();
        }
    }

    /// `cacheKey($name, $attributes)`: `None` when an attribute value is
    /// not scalar.
    fn cache_key(name: &str, attributes: &PhpArray) -> Option<Vec<u8>> {
        if attributes.values().any(|value| {
            !matches!(
                value,
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
            )
        }) {
            return None;
        }

        let key = Value::Array(PhpArray::list([
            Value::from(name),
            Value::Array(attributes.clone()),
        ]));
        Some(serialize(&key).as_bytes().to_vec())
    }

    fn do_render_icon(&self, name: &str, attributes: &PhpArray) -> Result<String, Error> {
        let icon_name = match self.options.icon_aliases.get(&Key::from(name)) {
            Some(Value::Null) | None => name.to_owned(),
            Some(alias) => {
                String::from_utf8_lossy(alias.to_php_string().unwrap_or_default().as_bytes())
                    .into_owned()
            }
        };
        let icon = self.registry.get(&icon_name)?;

        let (set_attributes, suffix_attributes) = match name.find(':') {
            Some(pos) if pos > 0 => self.resolve_attributes(name, pos),
            _ => match icon_name.find(':') {
                Some(pos) if icon_name != name && pos > 0 => {
                    self.resolve_attributes(&icon_name, pos)
                }
                _ => (PhpArray::new(), PhpArray::new()),
            },
        };

        let icon = icon.with_attributes(&spread(&[
            &self.options.default_icon_attributes,
            &set_attributes,
            &suffix_attributes,
            attributes,
        ]))?;

        Ok(Self::set_aria_hidden(icon)?.to_html())
    }

    fn resolve_attributes(&self, name: &str, pos: usize) -> (PhpArray, PhpArray) {
        let prefix = &name[..pos];

        (
            array_at(&self.options.icon_sets_attributes, prefix.as_bytes()),
            self.find_suffix_attributes(prefix, &name[pos + 1..]),
        )
    }

    fn find_suffix_attributes(&self, prefix: &str, icon_name_part: &str) -> PhpArray {
        for (suffix, config) in
            array_at(&self.options.icon_suffix_attributes, prefix.as_bytes()).iter()
        {
            let suffix = suffix.bytes();
            let mut ending = b"-".to_vec();
            ending.extend_from_slice(&suffix);
            if suffix.is_empty() || icon_name_part.as_bytes().ends_with(&ending) {
                return match config {
                    Value::Array(config) => config.clone(),
                    _ => PhpArray::new(),
                };
            }
        }

        PhpArray::new()
    }

    fn set_aria_hidden(icon: Icon) -> Result<Icon, Error> {
        // "false" marks an omitted attribute, it provides no textual alternative
        let attributes = icon.attributes();
        let is_set = |name: &str| {
            attributes
                .get(&Key::from(name))
                .is_some_and(|value| !matches!(value, Value::Bool(false) | Value::Null))
        };
        if !is_set("aria-hidden")
            && !is_set("aria-label")
            && !is_set("aria-labelledby")
            && !is_set("title")
        {
            let mut hidden = PhpArray::new();
            hidden.insert("aria-hidden", Value::from("true"));
            return icon.with_attributes(&hidden);
        }

        Ok(icon)
    }
}

impl IconRendererInterface for IconRenderer {
    fn render_icon(&self, name: &str, attributes: &PhpArray) -> Result<String, Error> {
        let Some(key) = Self::cache_key(name, attributes) else {
            return self.do_render_icon(name, attributes);
        };

        if let Some(svg) = self.rendered.lock().ok().and_then(|r| r.get(&key).cloned()) {
            return Ok(svg);
        }

        let svg = self.do_render_icon(name, attributes)?;
        if let Ok(mut rendered) = self.rendered.lock() {
            if rendered.len() >= MAX_RENDERED {
                rendered.clear();
            }
            rendered.insert(key, svg.clone());
        }

        Ok(svg)
    }
}
