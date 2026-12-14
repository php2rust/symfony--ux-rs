//! Port of `Symfony\UX\Map\Rectangle`: a rectangle between two corners.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Rectangle.php

use php_value::{PhpArray, PhpString, Value, php_array};

use crate::args::{self, CONVERTED, Param};
use crate::element::Element;
use crate::error::Error;
use crate::info_window::InfoWindow;
use crate::point::Point;

/// `Rectangle::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Rectangle";

/// `final class Rectangle implements Element`.
#[derive(Debug, Clone, PartialEq)]
pub struct Rectangle {
    /// `$southWest`.
    pub south_west: Point,
    /// `$northEast`.
    pub north_east: Point,
    /// `$infoWindow`.
    pub info_window: Option<InfoWindow>,
    /// `$extra`: data for the JavaScript side.
    pub extra: PhpArray,
    /// `$id`.
    pub id: Option<PhpString>,
}

impl Rectangle {
    /// `new Rectangle($southWest, $northEast)`.
    #[must_use]
    pub fn new(south_west: Point, north_east: Point) -> Self {
        Self {
            south_west,
            north_east,
            info_window: None,
            extra: PhpArray::new(),
            id: None,
        }
    }

    /// `fromArray($rectangle)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without a corner, PHP's `TypeError`
    /// when a value is of the wrong type, the binding errors of `new
    /// self(...$rectangle)`, and those of the nested objects.
    pub fn from_value(rectangle: &Value) -> Result<Self, Error> {
        let rectangle = args::array(&format!("{CLASS}::fromArray"), 1, "rectangle", rectangle)?;
        if !args::isset(rectangle, "southWest") {
            return Err(Error::invalid_argument(
                "The \"southWest\" point is required to create a Rectangle.",
            ));
        }
        let south_west = Point::from_value(&args::get(rectangle, "southWest"))?;
        if !args::isset(rectangle, "northEast") {
            return Err(Error::invalid_argument(
                "The \"northEast\" point is required to create a Rectangle.",
            ));
        }
        let north_east = Point::from_value(&args::get(rectangle, "northEast"))?;
        let info_window = if args::isset(rectangle, "infoWindow") {
            Some(InfoWindow::from_value(&args::get(rectangle, "infoWindow"))?)
        } else {
            None
        };
        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::required("southWest", CONVERTED),
                Param::required("northEast", CONVERTED),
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
            rectangle,
        )?;
        Ok(Self {
            south_west,
            north_east,
            info_window,
            extra: args::array_value(&values[3]),
            id: args::string(&values[4]),
        })
    }
}

impl Element for Rectangle {
    fn id(&self) -> Option<&PhpString> {
        self.id.as_ref()
    }

    /// `toArray()`.
    fn to_array(&self) -> PhpArray {
        php_array![
            "southWest" => self.south_west.to_array(),
            "northEast" => self.north_east.to_array(),
            "infoWindow" => args::nullable(self.info_window.as_ref().map(InfoWindow::to_array)),
            "extra" => self.extra.clone(),
            "id" => args::nullable(self.id.clone()),
        ]
    }
}
