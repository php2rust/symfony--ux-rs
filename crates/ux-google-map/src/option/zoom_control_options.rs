//! Port of `Symfony\UX\Map\Bridge\Google\Option\ZoomControlOptions`: the options
//! of the zoom control.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Option/ZoomControlOptions.php

use php_value::{PhpArray, Value, php_array};
use symfony_ux_map::{Error, args};

use super::control_position::ControlPosition;

/// `ZoomControlOptions::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\Option\\ZoomControlOptions";

/// `final class ZoomControlOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomControlOptions {
    /// `$position`.
    pub position: ControlPosition,
}

impl Default for ZoomControlOptions {
    /// `new ZoomControlOptions()`.
    fn default() -> Self {
        Self {
            position: ControlPosition::InlineEndBlockEnd,
        }
    }
}

impl ZoomControlOptions {
    /// `ZoomControlOptions::fromArray($array)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` and `ValueError`.
    pub fn from_value(array: &Value) -> Result<Self, Error> {
        let array = args::array(&format!("{CLASS}::fromArray"), 1, "array", array)?;
        Ok(Self {
            position: ControlPosition::from_value(&args::get(array, "position"))?,
        })
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(self) -> PhpArray {
        php_array!["position" => self.position.value()]
    }
}
