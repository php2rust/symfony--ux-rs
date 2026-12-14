//! Port of `Symfony\UX\Map\Bridge\Google\Option\MapTypeControlOptions`: the
//! options of the map type control.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Option/MapTypeControlOptions.php

use php_value::{PhpArray, Value, php_array};
use symfony_ux_map::{Error, args};

use super::control_position::ControlPosition;
use super::map_type_control_style::MapTypeControlStyle;

/// `MapTypeControlOptions::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\Option\\MapTypeControlOptions";

/// `final class MapTypeControlOptions`.
#[derive(Debug, Clone, PartialEq)]
pub struct MapTypeControlOptions {
    /// `$mapTypeIds` (`'hybrid'`, `'roadmap'`, `'satellite'`,
    /// `'terrain'` or another id).
    pub map_type_ids: PhpArray,
    /// `$position`.
    pub position: ControlPosition,
    /// `$style`.
    pub style: MapTypeControlStyle,
}

impl Default for MapTypeControlOptions {
    /// `new MapTypeControlOptions()`.
    fn default() -> Self {
        Self {
            map_type_ids: PhpArray::new(),
            position: ControlPosition::BlockStartInlineStart,
            style: MapTypeControlStyle::Default,
        }
    }
}

impl MapTypeControlOptions {
    /// `new MapTypeControlOptions($mapTypeIds, $position, $style)`.
    #[must_use]
    pub const fn new(
        map_type_ids: PhpArray,
        position: ControlPosition,
        style: MapTypeControlStyle,
    ) -> Self {
        Self {
            map_type_ids,
            position,
            style,
        }
    }

    /// `MapTypeControlOptions::fromArray($array)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` and `ValueError`.
    pub fn from_value(array: &Value) -> Result<Self, Error> {
        let array = args::array(&format!("{CLASS}::fromArray"), 1, "array", array)?;
        // The arguments are evaluated before the constructor checks them.
        let map_type_ids = args::get(array, "mapTypeIds");
        let position = ControlPosition::from_value(&args::get(array, "position"))?;
        let style = MapTypeControlStyle::from_value(&args::get(array, "style"))?;
        let map_type_ids = args::typed(
            &format!("{CLASS}::__construct"),
            1,
            "mapTypeIds",
            "array",
            &map_type_ids,
        )?;
        Ok(Self::new(args::array_value(&map_type_ids), position, style))
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        php_array![
            "mapTypeIds" => Value::Array(self.map_type_ids.clone()),
            "position" => self.position.value(),
            "style" => self.style.value(),
        ]
    }
}
