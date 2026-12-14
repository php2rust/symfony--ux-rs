//! Port of `Symfony\UX\Map\Circle`: a circle, its radius in meters.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Circle.php

use php_value::{PhpArray, PhpString, Value, php_array};

use crate::args::{self, CONVERTED, Param};
use crate::element::Element;
use crate::error::Error;
use crate::info_window::InfoWindow;
use crate::point::{Point, float_string};

/// `Circle::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Circle";

/// `final class Circle implements Element`.
#[derive(Debug, Clone, PartialEq)]
pub struct Circle {
    /// `$center`.
    pub center: Point,
    /// `$radius`.
    pub radius: f64,
    /// `$infoWindow`.
    pub info_window: Option<InfoWindow>,
    /// `$extra`: data for the JavaScript side.
    pub extra: PhpArray,
    /// `$id`.
    pub id: Option<PhpString>,
}

impl Circle {
    /// `new Circle($center, $radius)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the radius is not greater than 0.
    pub fn new(center: Point, radius: f64) -> Result<Self, Error> {
        if radius <= 0.0 {
            return Err(Error::invalid_argument(format!(
                "Radius must be greater than 0, \"{}\" given.",
                float_string(radius)
            )));
        }
        Ok(Self {
            center,
            radius,
            info_window: None,
            extra: PhpArray::new(),
            id: None,
        })
    }

    /// `fromArray($circle)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without a center or a radius, PHP's
    /// `TypeError` when a value is of the wrong type, the binding errors
    /// of `new self(...$circle)`, and those of the nested objects.
    pub fn from_value(circle: &Value) -> Result<Self, Error> {
        let circle = args::array(&format!("{CLASS}::fromArray"), 1, "circle", circle)?;
        if !args::isset(circle, "center") {
            return Err(Error::invalid_argument(
                "The \"center\" parameter is required.",
            ));
        }
        if !args::isset(circle, "radius") {
            return Err(Error::invalid_argument(
                "The \"radius\" parameter is required.",
            ));
        }
        let center = Point::from_value(&args::get(circle, "center"))?;
        let info_window = if args::isset(circle, "infoWindow") {
            Some(InfoWindow::from_value(&args::get(circle, "infoWindow"))?)
        } else {
            None
        };
        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::required("center", CONVERTED),
                Param::required("radius", "float"),
                Param::optional(
                    "infoWindow",
                    if info_window.is_some() {
                        CONVERTED
                    } else {
                        "?Symfony\\UX\\Map\\InfoWindow"
                    },
                    Value::Null,
                ),
                Param::optional("extra", "array", Value::Array(PhpArray::new())),
                Param::optional("id", "?string", Value::Null),
            ],
            circle,
        )?;
        let mut this = Self::new(center, args::float(&values[1]).unwrap_or_default())?;
        this.info_window = info_window;
        this.extra = args::array_value(&values[3]);
        this.id = args::string(&values[4]);
        Ok(this)
    }
}

impl Element for Circle {
    fn id(&self) -> Option<&PhpString> {
        self.id.as_ref()
    }

    /// `toArray()`.
    fn to_array(&self) -> PhpArray {
        php_array![
            "center" => self.center.to_array(),
            "radius" => self.radius,
            "infoWindow" => args::nullable(self.info_window.as_ref().map(InfoWindow::to_array)),
            "extra" => self.extra.clone(),
            "id" => args::nullable(self.id.clone()),
        ]
    }
}
