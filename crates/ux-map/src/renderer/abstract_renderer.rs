//! Port of `Symfony\UX\Map\Renderer\AbstractRenderer`: renders a map as
//! the `<div>` of the bridge's Stimulus controller, with the map's
//! elements (each with a computed `@id`) as controller values.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/AbstractRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "options and services are shared (Arc), as PHP shares objects"
)]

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

    /// `getMapAttributes($map)`.
    fn get_map_attributes(&self, map: &Map) -> Result<PhpArray, Error> {
        let mut attrs = map.to_array()?;

        for property in ELEMENTS {
            let Value::Array(elements) = args::get(&attrs, property) else {
                continue;
            };
            let mut computed = PhpArray::new();
            for (key, element) in elements.iter() {
                let mut element_attrs = element.clone();
                if property == "markers" {
                    self.generate_icon_html(&mut element_attrs)?;
                }
                if let Value::Array(array) = &mut element_attrs {
                    array.insert("@id", Value::String(compute_id(element)?));
                }
                computed.insert(key.clone(), element_attrs);
            }
            attrs.insert(property, Value::Array(computed));
        }

        Ok(attrs)
    }

    /// Adds `_generated_html` to a marker whose icon is a UX icon.
    fn generate_icon_html(&self, marker: &mut Value) -> Result<(), Error> {
        let Value::Array(marker) = marker else {
            return Ok(());
        };
        let Value::Array(mut icon) = args::get(marker, "icon") else {
            return Ok(());
        };
        let is_ux_icon = matches!(
            args::get(&icon, "type"),
            Value::String(s) if s.as_bytes() == IconType::UxIcon.value().as_bytes()
        );
        if !is_ux_icon {
            return Ok(());
        }

        let name = string(&args::get(&icon, "name"))?;
        let html = self.ux_icon_renderer.render(
            &name.to_string_lossy(),
            &php_array![
                "width" => args::get(&icon, "width"),
                "height" => args::get(&icon, "height"),
            ],
        )?;
        icon.insert("_generated_html", Value::String(PhpString::from(html)));
        marker.insert("icon", Value::Array(icon));
        Ok(())
    }
}

/// `hash('xxh3', json_encode($array, \JSON_THROW_ON_ERROR))`.
fn compute_id(array: &Value) -> Result<PhpString, Error> {
    let json = match json::encode(array, JSON_THROW_ON_ERROR, JSON_DEPTH) {
        Ok(encoded) => encoded.json.unwrap_or_default(),
        Err(EncodeFailure::Thrown(thrown)) => return Err(thrown.into()),
        Err(EncodeFailure::Json { error, .. }) => {
            return Err(Error::new("JsonException", error.message()));
        }
    };

    Ok(PhpString::from(format!(
        "{:016x}",
        XxHash3_64::oneshot(json.as_bytes())
    )))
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
