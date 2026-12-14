//! Port of `Symfony\UX\Map\Bridge\Leaflet\Option\ControlPosition`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-leaflet-map src/Option/ControlPosition.php

use php_value::Value;
use symfony_ux_map::{Error, args};

/// `ControlPosition::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Leaflet\\Option\\ControlPosition";

/// `enum ControlPosition: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlPosition {
    /// `TOP_LEFT = 'topleft'`.
    TopLeft,
    /// `TOP_RIGHT = 'topright'`.
    TopRight,
    /// `BOTTOM_LEFT = 'bottomleft'`.
    BottomLeft,
    /// `BOTTOM_RIGHT = 'bottomright'`.
    BottomRight,
}

impl ControlPosition {
    /// `ControlPosition::cases()`.
    pub const CASES: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    /// `->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::TopLeft => "topleft",
            Self::TopRight => "topright",
            Self::BottomLeft => "bottomleft",
            Self::BottomRight => "bottomright",
        }
    }

    /// `ControlPosition::from($value)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a value that is not a string, and its
    /// `ValueError` for a string that is not a case.
    pub fn from_value(value: &Value) -> Result<Self, Error> {
        let value = args::typed(&format!("{CLASS}::from"), 1, "value", "string", value)?;
        let text = args::string(&value).unwrap_or_default();
        Self::CASES
            .into_iter()
            .find(|case| case.value().as_bytes() == text.as_bytes())
            .ok_or_else(|| {
                Error::new(
                    "ValueError",
                    format!(
                        "\"{}\" is not a valid backing value for enum {CLASS}",
                        text.to_string_lossy()
                    ),
                )
            })
    }
}
