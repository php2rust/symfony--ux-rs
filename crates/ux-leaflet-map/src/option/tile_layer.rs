//! Port of `Symfony\UX\Map\Bridge\Leaflet\Option\TileLayer`: a tile layer
//! of a Leaflet map.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-leaflet-map src/Option/TileLayer.php

use php_value::{PhpArray, PhpString, Value, php_array};
use symfony_ux_map::Error;
use symfony_ux_map::args::{self, Param};

/// `TileLayer::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Bridge\\Leaflet\\Option\\TileLayer";

/// `final class TileLayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct TileLayer {
    url: PhpString,
    attribution: PhpString,
    options: PhpArray,
}

impl TileLayer {
    /// `new TileLayer($url, $attribution, $options)`.
    #[must_use]
    pub fn new(
        url: impl Into<PhpString>,
        attribution: impl Into<PhpString>,
        options: PhpArray,
    ) -> Self {
        Self {
            url: url.into(),
            attribution: attribution.into(),
            options,
        }
    }

    /// `TileLayer::fromArray($array)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for an argument that is not an array or a value
    /// of the wrong type (a missing key is `null`).
    pub fn from_value(array: &Value) -> Result<Self, Error> {
        let array = args::array(&format!("{CLASS}::fromArray"), 1, "array", array)?;
        let arguments = php_array![
            "url" => args::get(array, "url"),
            "attribution" => args::get(array, "attribution"),
            "options" => args::get(array, "options"),
        ];
        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::required("url", "string"),
                Param::required("attribution", "string"),
                Param::optional("options", "array", Value::Array(PhpArray::new())),
            ],
            &arguments,
        )?;
        Ok(Self {
            url: args::string(&values[0]).unwrap_or_default(),
            attribution: args::string(&values[1]).unwrap_or_default(),
            options: args::array_value(&values[2]),
        })
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        php_array![
            "url" => self.url.clone(),
            "attribution" => self.attribution.clone(),
            "options" => self.options.clone(),
        ]
    }
}
