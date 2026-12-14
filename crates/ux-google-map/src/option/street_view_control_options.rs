//! Port of `Symfony\UX\Map\Bridge\Google\Option\StreetViewControlOptions`: the options
//! of the Street View control.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Option/StreetViewControlOptions.php

use php_value::{PhpArray, Value, php_array};
use symfony_ux_map::{Error, args};

use super::control_position::ControlPosition;

/// `StreetViewControlOptions::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\Option\\StreetViewControlOptions";

/// `final class StreetViewControlOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreetViewControlOptions {
    /// `$position`.
    pub position: ControlPosition,
}

impl Default for StreetViewControlOptions {
    /// `new StreetViewControlOptions()`.
    fn default() -> Self {
        Self {
            position: ControlPosition::InlineEndBlockEnd,
        }
    }
}

impl StreetViewControlOptions {
    /// `StreetViewControlOptions::fromArray($array)`.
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
