//! Port of `Symfony\UX\Map\Bridge\Leaflet\LeafletOptions`: the options of
//! a Leaflet map (tile layer, attribution and zoom controls).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-leaflet-map src/LeafletOptions.php

#![expect(
    clippy::disallowed_types,
    reason = "options are an object the map and the caller share (Arc), as PHP shares objects"
)]
#![expect(
    clippy::struct_excessive_bools,
    reason = "the PHP class has the two control flags"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_ux_map::Error;
use symfony_ux_map::args::{self, CONVERTED, Param};
use symfony_ux_map::map_options_interface::MapOptionsInterface;
use symfony_ux_map::map_options_normalizer::LEAFLET_OPTIONS;

use crate::option::attribution_control_options::AttributionControlOptions;
use crate::option::tile_layer::TileLayer;
use crate::option::zoom_control_options::ZoomControlOptions;

/// `final class LeafletOptions`.
#[derive(Debug, Clone, PartialEq)]
pub struct LeafletOptions {
    /// `$tileLayer`: `None` for `false`.
    pub tile_layer: Option<TileLayer>,
    /// `$attributionControl`.
    pub attribution_control: bool,
    /// `$attributionControlOptions`.
    pub attribution_control_options: AttributionControlOptions,
    /// `$zoomControl`.
    pub zoom_control: bool,
    /// `$zoomControlOptions`.
    pub zoom_control_options: ZoomControlOptions,
}

impl Default for LeafletOptions {
    /// `new LeafletOptions()`.
    fn default() -> Self {
        Self {
            tile_layer: Some(TileLayer::new(
                "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
                "© <a href=\"https://www.openstreetmap.org/copyright\">OpenStreetMap</a>",
                PhpArray::new(),
            )),
            attribution_control: true,
            attribution_control_options: AttributionControlOptions::default(),
            zoom_control: true,
            zoom_control_options: ZoomControlOptions::default(),
        }
    }
}

impl LeafletOptions {
    /// `tileLayer($tileLayer)`.
    pub fn tile_layer(&mut self, tile_layer: Option<TileLayer>) -> &mut Self {
        self.tile_layer = tile_layer;
        self
    }

    /// `attributionControl($enable)`.
    pub const fn attribution_control(&mut self, enable: bool) -> &mut Self {
        self.attribution_control = enable;
        self
    }

    /// `attributionControlOptions($attributionControlOptions)`: also
    /// enables the control.
    pub fn attribution_control_options(&mut self, options: AttributionControlOptions) -> &mut Self {
        self.attribution_control = true;
        self.attribution_control_options = options;
        self
    }

    /// `zoomControl($enable)`.
    pub const fn zoom_control(&mut self, enable: bool) -> &mut Self {
        self.zoom_control = enable;
        self
    }

    /// `zoomControlOptions($zoomControlOptions)`: also enables the
    /// control.
    pub fn zoom_control_options(&mut self, options: ZoomControlOptions) -> &mut Self {
        self.zoom_control = true;
        self.zoom_control_options = options;
        self
    }

    /// `LeafletOptions::fromArray($array)`.
    ///
    /// # Errors
    ///
    /// The binding errors of `new self(...$array)`, PHP's `TypeError` and
    /// those of the nested options.
    pub fn from_array(array: &PhpArray) -> Result<Arc<dyn MapOptionsInterface>, Error> {
        Ok(Arc::new(Self::from_php_array(array)?))
    }

    /// `LeafletOptions::fromArray($array)`, as the concrete type.
    ///
    /// # Errors
    ///
    /// See [`LeafletOptions::from_array`].
    pub fn from_php_array(array: &PhpArray) -> Result<Self, Error> {
        let mut array = array.clone();
        // $array += ['attributionControl' => false, 'zoomControl' => false, 'tileLayer' => false];
        for key in ["attributionControl", "zoomControl", "tileLayer"] {
            if array.get(&key.into()).is_none() {
                array.insert(key, Value::Bool(false));
            }
        }

        let tile_layer_value = args::get(&array, "tileLayer");
        let tile_layer = if tile_layer_value.is_truthy() {
            Some(TileLayer::from_value(&tile_layer_value)?)
        } else {
            None
        };

        let attribution_control_options = if args::isset(&array, "attributionControlOptions") {
            array.insert("attributionControl", Value::Bool(true));
            Some(AttributionControlOptions::from_value(&args::get(
                &array,
                "attributionControlOptions",
            ))?)
        } else {
            None
        };

        let zoom_control_options = if args::isset(&array, "zoomControlOptions") {
            array.insert("zoomControl", Value::Bool(true));
            Some(ZoomControlOptions::from_value(&args::get(
                &array,
                "zoomControlOptions",
            ))?)
        } else {
            None
        };

        let values = args::call(
            &format!("{LEAFLET_OPTIONS}::__construct"),
            &[
                Param::optional(
                    "tileLayer",
                    if tile_layer.is_some() {
                        CONVERTED
                    } else {
                        "Symfony\\UX\\Map\\Bridge\\Leaflet\\Option\\TileLayer|false"
                    },
                    Value::Bool(false),
                ),
                Param::optional("attributionControl", "bool", Value::Bool(true)),
                Param::optional("attributionControlOptions", CONVERTED, Value::Null),
                Param::optional("zoomControl", "bool", Value::Bool(true)),
                Param::optional("zoomControlOptions", CONVERTED, Value::Null),
            ],
            &array,
        )?;

        Ok(Self {
            tile_layer,
            attribution_control: values[1].is_truthy(),
            attribution_control_options: attribution_control_options.unwrap_or_default(),
            zoom_control: values[3].is_truthy(),
            zoom_control_options: zoom_control_options.unwrap_or_default(),
        })
    }
}

impl MapOptionsInterface for LeafletOptions {
    fn class(&self) -> &str {
        LEAFLET_OPTIONS
    }

    fn to_array(&self) -> PhpArray {
        let mut array = php_array![
            "tileLayer" => self.tile_layer.as_ref().map_or(Value::Bool(false), |t| Value::Array(t.to_array())),
        ];

        if self.attribution_control {
            array.insert(
                "attributionControlOptions",
                Value::Array(self.attribution_control_options.to_array()),
            );
        }

        if self.zoom_control {
            array.insert(
                "zoomControlOptions",
                Value::Array(self.zoom_control_options.to_array()),
            );
        }

        array
    }
}
