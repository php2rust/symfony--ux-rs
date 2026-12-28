//! Port of `Symfony\UX\Map\Renderer\AbstractRenderer`: renders a map as
//! the `<div>` of the bridge's Stimulus controller, with the map's
//! elements (each with a computed `@id`) as controller values.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/AbstractRenderer.php src/Renderer/JsonList.php

#![expect(
    clippy::disallowed_types,
    reason = "options and services are shared (Arc), as PHP shares objects"
)]

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;

use php_value::json::{self, EncodeFailure, JSON_THROW_ON_ERROR};
use php_value::object::StdClass;
use php_value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::runtime::to_php_string;
use twox_hash::XxHash3_64;

use crate::args;
use crate::error::Error;
use crate::icon::icon::IconType;
use crate::icon::ux_icon_renderer::UxIconRenderer;
use crate::map::Map;
use crate::map_options_interface::MapOptionsInterface;

/// `json_encode()`'s default depth.
const JSON_DEPTH: usize = 512;

/// The element properties of `Map::toArray()` that get an `@id`, in
/// `getMapAttributes()` order.
const ELEMENTS: [&str; 5] = ["markers", "polygons", "polylines", "circles", "rectangles"];

/// The abstract methods of `AbstractRenderer` that a bridge's renderer
/// implements.
pub trait MapRenderer {
    /// `getName()`.
    fn get_name(&self) -> &str;

    /// `getProviderOptions()`.
    fn get_provider_options(&self) -> PhpArray;

    /// `getDefaultMapOptions()`.
    fn get_default_map_options(&self) -> Arc<dyn MapOptionsInterface>;

    /// `tapOptions($options)`: by default the options as they are.
    ///
    /// # Errors
    ///
    /// What the bridge's `tapOptions()` throws.
    fn tap_options(
        &self,
        options: Arc<dyn MapOptionsInterface>,
    ) -> Result<Arc<dyn MapOptionsInterface>, Error> {
        Ok(options)
    }
}

/// `abstract class AbstractRenderer`: the private properties; a bridge's
/// renderer holds one and calls [`AbstractRenderer::render_map`] with
/// itself.
#[derive(Debug, Clone)]
pub struct AbstractRenderer {
    stimulus: StimulusHelper,
    ux_icon_renderer: Arc<UxIconRenderer>,
}

impl AbstractRenderer {
    /// `parent::__construct($stimulus, $uxIconRenderer)`.
    #[must_use]
    pub const fn new(stimulus: StimulusHelper, ux_icon_renderer: Arc<UxIconRenderer>) -> Self {
        Self {
            stimulus,
            ux_icon_renderer,
        }
    }

    /// `renderMap($map, $attributes)`.
    ///
    /// # Errors
    ///
    /// `Map::toArray()`'s errors, those of `json_encode()` and of the UX
    /// icon renderer, and the escaper's.
    pub fn render_map<R: MapRenderer + ?Sized>(
        &self,
        renderer: &R,
        map: &mut Map,
        attributes: &PhpArray,
    ) -> Result<String, Error> {
        let default_map_options = renderer.get_default_map_options();
        let replace = map.get_options().is_none_or(|options| {
            !options
                .class()
                .eq_ignore_ascii_case(default_map_options.class())
        });
        if replace {
            map.options(default_map_options);
        }

        if let Some(options) = map.get_options().cloned() {
            map.options(renderer.tap_options(options)?);
        }

        let mut controllers: Vec<(PhpString, PhpArray)> = Vec::new();
        let controller = args::get(attributes, "data-controller");
        if controller.is_truthy() {
            controllers.push((string(&controller)?, PhpArray::new()));
        }
        let mut values = php_array![
            "provider-options" => StdClass::object(renderer.get_provider_options()),
        ];
        for (key, value) in self.get_map_attributes(map)?.iter() {
            values.insert(key.clone(), value.clone());
        }
        let name = PhpString::from(format!("@symfony/ux-{}-map/map", renderer.get_name()));
        if let Some(slot) = controllers.iter_mut().find(|(n, _)| *n == name) {
            slot.1 = values;
        } else {
            controllers.push((name, values));
        }

        let stimulus_attributes = self.stimulus.create_stimulus_attributes();
        let empty = PhpArray::new();
        for (name, controller_values) in &controllers {
            stimulus_attributes.add_controller(
                name.as_bytes(),
                controller_values,
                &empty,
                &empty,
            )?;
        }

        for (name, value) in attributes.iter() {
            let name = key_string(name);
            if name.as_bytes() == b"data-controller" {
                continue;
            }

            match value {
                Value::Bool(true) => {
                    stimulus_attributes.add_attribute(name.as_bytes(), name.as_bytes())?;
                }
                Value::Bool(false) => {}
                other => {
                    stimulus_attributes
                        .add_attribute(name.as_bytes(), string(other)?.as_bytes())?;
                }
            }
        }

        Ok(format!(
            "<div {}></div>",
            stimulus_attributes.render()?.to_string_lossy()
        ))
    }

    /// `getMapAttributes($map)`: the elements are the encoded JSON lists of
    /// `Renderer\JsonList`, which the Stimulus attributes take as they are.
    fn get_map_attributes(&self, map: &Map) -> Result<PhpArray, Error> {
        let mut attrs = map.to_array()?;
        // `$icons`: the index of each SVG, by its HTML
        let mut icons = PhpArray::new();
        // `$generatedIcons`, by name, width and height
        let mut generated_icons: HashMap<PhpString, PhpString> = HashMap::new();

        for property in ELEMENTS {
            let Value::Array(elements) = args::get(&attrs, property) else {
                continue;
            };
            let mut items = Vec::with_capacity(elements.len());
            for element in elements.values() {
                let marker = if property == "markers" {
                    self.with_generated_icon(element, &mut icons, &mut generated_icons)?
                } else {
                    None
                };
                items.push(match marker {
                    Some(marker) => encode(&marker, Some(&hash(&json_encode(element)?)))?,
                    None => encode(element, None)?,
                });
            }
            attrs.insert(property, json_list(&items));
        }

        if !icons.is_empty() {
            attrs.insert(
                "icons",
                Value::Array(PhpArray::list(icons.keys().map(|html| match html {
                    Key::Int(i) => Value::Int(*i),
                    Key::Str(html) => Value::String(html.clone()),
                }))),
            );
        }

        Ok(attrs)
    }

    /// The marker with the index of its SVG as `_generated_html`, or `None`
    /// for a marker without a UX icon. Markers overwhelmingly share the
    /// same icon, so each SVG is written once.
    fn with_generated_icon(
        &self,
        marker: &Value,
        icons: &mut PhpArray,
        generated_icons: &mut HashMap<PhpString, PhpString>,
    ) -> Result<Option<Value>, Error> {
        let Value::Array(marker) = marker else {
            return Ok(None);
        };
        let Value::Array(mut icon) = args::get(marker, "icon") else {
            return Ok(None);
        };
        let is_ux_icon = matches!(
            args::get(&icon, "type"),
            Value::String(s) if s.as_bytes() == IconType::UxIcon.value().as_bytes()
        );
        if !is_ux_icon {
            return Ok(None);
        }

        let name = string(&args::get(&icon, "name"))?;
        let width = args::get(&icon, "width");
        let height = args::get(&icon, "height");
        let icon_key = PhpString::from(
            [
                name.as_bytes(),
                string(&width)?.as_bytes(),
                string(&height)?.as_bytes(),
            ]
            .join(&b'|'),
        );
        let html = match generated_icons.entry(icon_key) {
            Entry::Occupied(html) => html.into_mut(),
            Entry::Vacant(entry) => entry.insert(PhpString::from(self.ux_icon_renderer.render(
                &name.to_string_lossy(),
                &php_array!["width" => width, "height" => height],
            )?)),
        };

        let html = Key::from_bytes(html.as_bytes());
        let index = icons.get(&html).cloned().unwrap_or_else(|| {
            let index = Value::Int(i64::try_from(icons.len()).unwrap_or(i64::MAX));
            icons.insert(html, index.clone());
            index
        });
        icon.insert("_generated_html", index);
        let mut marker = marker.clone();
        marker.insert("icon", Value::Array(icon));
        Ok(Some(Value::Array(marker)))
    }
}

/// `$encode($element, $id)`: the JSON of an element, with its `@id` (by
/// default the hash of the JSON) appended.
fn encode(element: &Value, id: Option<&str>) -> Result<Vec<u8>, Error> {
    let mut json = json_encode(element)?;
    let id = id.map_or_else(|| hash(&json), str::to_owned);
    json.pop();
    json.extend_from_slice(format!(",\"@id\":\"{id}\"}}").as_bytes());
    Ok(json)
}

/// `(string) new JsonList($items)`: a list of already encoded JSON objects.
fn json_list(items: &[Vec<u8>]) -> Value {
    let mut json = vec![b'['];
    json.extend_from_slice(&items.join(&b','));
    json.push(b']');
    Value::String(PhpString::from(json))
}

/// `json_encode($value, \JSON_THROW_ON_ERROR)`.
fn json_encode(value: &Value) -> Result<Vec<u8>, Error> {
    match json::encode(value, JSON_THROW_ON_ERROR, JSON_DEPTH) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default().into()),
        Err(EncodeFailure::Thrown(thrown)) => Err(thrown.into()),
        Err(EncodeFailure::Json { error, .. }) => Err(Error::new("JsonException", error.message())),
    }
}

/// `hash('xxh3', $json)`.
fn hash(json: &[u8]) -> String {
    format!("{:016x}", XxHash3_64::oneshot(json))
}

/// An array key as a string.
fn key_string(key: &Key) -> PhpString {
    match key {
        Key::Int(i) => PhpString::from(i.to_string()),
        Key::Str(s) => s.clone(),
    }
}

/// `(string) $value`.
fn string(value: &Value) -> Result<PhpString, Error> {
    to_php_string(value).map_err(Error::from)
}
