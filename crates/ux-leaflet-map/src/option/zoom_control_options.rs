//! Port of `Symfony\UX\Map\Bridge\Leaflet\Option\ZoomControlOptions`: the
//! options of the zoom control.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-leaflet-map src/Option/ZoomControlOptions.php

use php_value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_ux_map::Error;
use symfony_ux_map::args::{self, CONVERTED, Param};

use super::control_position::ControlPosition;

/// `ZoomControlOptions::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Leaflet\\Option\\ZoomControlOptions";

/// `final class ZoomControlOptions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoomControlOptions {
    /// `$position`.
    pub position: ControlPosition,
    /// `$zoomInText`.
    pub zoom_in_text: PhpString,
    /// `$zoomInTitle`.
    pub zoom_in_title: PhpString,
    /// `$zoomOutText`.
    pub zoom_out_text: PhpString,
    /// `$zoomOutTitle`.
    pub zoom_out_title: PhpString,
}

impl Default for ZoomControlOptions {
    /// `new ZoomControlOptions()`.
    fn default() -> Self {
        Self {
            position: ControlPosition::TopLeft,
            zoom_in_text: PhpString::from("<span aria-hidden=\"true\">+</span>"),
            zoom_in_title: PhpString::from("Zoom in"),
            zoom_out_text: PhpString::from("<span aria-hidden=\"true\">&#x2212;</span>"),
            zoom_out_title: PhpString::from("Zoom out"),
        }
    }
}

impl ZoomControlOptions {
    /// `ZoomControlOptions::fromArray($array)`: `new self(...$array)`.
    ///
    /// # Errors
    ///
    /// PHP's binding errors, `TypeError` and `ValueError`.
    pub fn from_value(array: &Value) -> Result<Self, Error> {
        let array = args::array(&format!("{CLASS}::fromArray"), 1, "array", array)?;
        let defaults = Self::default();
        let position = if args::isset(array, "position") {
            Some(ControlPosition::from_value(&args::get(array, "position"))?)
        } else {
            None
        };
        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::optional(
                    "position",
                    // A given `null` is checked; a converted or omitted one is not.
                    if position.is_none() && array.get(&Key::from("position")).is_some() {
                        "Symfony\\UX\\Map\\Bridge\\Leaflet\\Option\\ControlPosition"
                    } else {
                        CONVERTED
                    },
                    Value::Null,
                ),
                Param::optional(
                    "zoomInText",
                    "string",
                    Value::String(defaults.zoom_in_text.clone()),
                ),
                Param::optional(
                    "zoomInTitle",
                    "string",
                    Value::String(defaults.zoom_in_title.clone()),
                ),
                Param::optional(
                    "zoomOutText",
                    "string",
                    Value::String(defaults.zoom_out_text.clone()),
                ),
                Param::optional(
                    "zoomOutTitle",
                    "string",
                    Value::String(defaults.zoom_out_title.clone()),
                ),
            ],
            array,
        )?;
        let string = |index: usize| args::string(&values[index]).unwrap_or_default();
        Ok(Self {
            position: position.unwrap_or(defaults.position),
            zoom_in_text: string(1),
            zoom_in_title: string(2),
            zoom_out_text: string(3),
            zoom_out_title: string(4),
        })
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        php_array![
            "position" => self.position.value(),
            "zoomInText" => self.zoom_in_text.clone(),
            "zoomInTitle" => self.zoom_in_title.clone(),
            "zoomOutText" => self.zoom_out_text.clone(),
            "zoomOutTitle" => self.zoom_out_title.clone(),
        ]
    }
}
