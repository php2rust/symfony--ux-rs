//! Port of `Symfony\UX\Map\Point`: a point on the map, latitude and
//! longitude in degrees.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Point.php

use php_value::{PhpArray, Value, php_array};

use crate::args::{self, Param};
use crate::error::Error;

/// `Point::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Point";

/// `final class Point`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// `$latitude`.
    pub latitude: f64,
    /// `$longitude`.
    pub longitude: f64,
}

/// `\sprintf('%s', $float)`.
pub(crate) fn float_string(value: f64) -> String {
    Value::Float(value)
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

impl Point {
    /// `new Point($latitude, $longitude)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a latitude outside [-90, 90] or a
    /// longitude outside [-180, 180].
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, Error> {
        if !(-90.0..=90.0).contains(&latitude) && !latitude.is_nan() {
            return Err(Error::invalid_argument(format!(
                "Latitude must be between -90 and 90 degrees, \"{}\" given.",
                float_string(latitude)
            )));
        }

        if !(-180.0..=180.0).contains(&longitude) && !longitude.is_nan() {
            return Err(Error::invalid_argument(format!(
                "Longitude must be between -180 and 180 degrees, \"{}\" given.",
                float_string(longitude)
            )));
        }

        Ok(Self {
            latitude,
            longitude,
        })
    }

    /// `getLatitude()`.
    #[must_use]
    pub const fn get_latitude(&self) -> f64 {
        self.latitude
    }

    /// `getLongitude()`.
    #[must_use]
    pub const fn get_longitude(&self) -> f64 {
        self.longitude
    }

    /// `toArray()`: `['lat' => ..., 'lng' => ...]`.
    #[must_use]
    pub fn to_array(self) -> PhpArray {
        php_array!["lat" => self.latitude, "lng" => self.longitude]
    }

    /// `fromArray($point)`: `['lat' => ..., 'lng' => ...]` or `[$lat,
    /// $lng]`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when `$point` is not an array or a coordinate is
    /// not a number, the binding errors of `new self(...$point)`, and the
    /// constructor's.
    pub fn from_value(point: &Value) -> Result<Self, Error> {
        let point = args::array(&format!("{CLASS}::fromArray"), 1, "point", point)?;
        Self::from_array(point)
    }

    /// `fromArray($point)` of an array.
    ///
    /// # Errors
    ///
    /// As [`Point::from_value`].
    pub fn from_array(point: &PhpArray) -> Result<Self, Error> {
        let arguments = if args::isset(point, "lat") && args::isset(point, "lng") {
            php_array![
                0 => args::get(point, "lat"),
                1 => args::get(point, "lng"),
            ]
        } else {
            point.clone()
        };
        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::required("latitude", "float"),
                Param::required("longitude", "float"),
            ],
            &arguments,
        )?;
        Self::new(
            args::float(&values[0]).unwrap_or_default(),
            args::float(&values[1]).unwrap_or_default(),
        )
    }
}

impl From<Point> for Value {
    fn from(point: Point) -> Self {
        Self::Array(point.to_array())
    }
}
