//! Port of `Symfony\UX\Map\Bridge\Google\Option\FullscreenControlOptions`: the options
//! of the fullscreen control.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-google-map src/Option/FullscreenControlOptions.php

use php_value::{PhpArray, Value, php_array};
use symfony_ux_map::{Error, args};

use super::control_position::ControlPosition;

/// `FullscreenControlOptions::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\Option\\FullscreenControlOptions";

/// `final class FullscreenControlOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullscreenControlOptions {
    /// `$position`.
    pub position: ControlPosition,
}

impl Default for FullscreenControlOptions {
    /// `new FullscreenControlOptions()`.
    fn default() -> Self {
        Self {
            position: ControlPosition::InlineEndBlockStart,
        }
    }
}

impl FullscreenControlOptions {
    /// `FullscreenControlOptions::fromArray($array)`.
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
