//! Port of `Symfony\UX\Map\Bridge\Leaflet\Option\AttributionControlOptions`:
//! the options of the attribution control.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-leaflet-map src/Option/AttributionControlOptions.php

use php_value::{PhpArray, PhpString, Value, php_array};
use symfony_ux_map::{Error, args};

use super::control_position::ControlPosition;

/// `AttributionControlOptions::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Leaflet\\Option\\AttributionControlOptions";

/// `final class AttributionControlOptions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributionControlOptions {
    /// `$position`.
    pub position: ControlPosition,
    /// `$prefix`: `None` for `false`.
    pub prefix: Option<PhpString>,
}

impl Default for AttributionControlOptions {
    /// `new AttributionControlOptions()`.
    fn default() -> Self {
        Self {
            position: ControlPosition::BottomRight,
            prefix: Some(PhpString::from("Leaflet")),
        }
    }
}

impl AttributionControlOptions {
    /// `AttributionControlOptions::fromArray($array)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` and `ValueError` for values of the wrong type.
    pub fn from_value(array: &Value) -> Result<Self, Error> {
        let array = args::array(&format!("{CLASS}::fromArray"), 1, "array", array)?;
        let position = ControlPosition::from_value(&args::get(array, "position"))?;
        let prefix = match args::get(array, "prefix") {
            Value::Bool(false) => None,
            other => {
                let prefix = args::typed(
                    &format!("{CLASS}::__construct"),
                    2,
                    "prefix",
                    "string|false",
                    &other,
                )?;
                args::string(&prefix)
            }
        };
        Ok(Self { position, prefix })
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        php_array![
            "position" => self.position.value(),
            "prefix" => self.prefix.clone().map_or(Value::Bool(false), Value::String),
        ]
    }
}
