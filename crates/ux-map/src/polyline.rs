//! Port of `Symfony\UX\Map\Polyline`: a line through points.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Polyline.php

use php_value::{PhpArray, PhpString, Value, php_array};

use crate::args::{self, CONVERTED, Param};
use crate::element::Element;
use crate::error::Error;
use crate::info_window::InfoWindow;
use crate::point::Point;
use crate::polygon::{path_array, path_from};

/// `Polyline::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Polyline";

/// `final class Polyline implements Element`.
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    /// `$points`.
    pub points: Vec<Point>,
    /// `$infoWindow`.
    pub info_window: Option<InfoWindow>,
    /// `$extra`: data for the JavaScript side.
    pub extra: PhpArray,
    /// `$id`.
    pub id: Option<PhpString>,
}

impl Polyline {
    /// `new Polyline($points)`.
    #[must_use]
    pub fn new(points: Vec<Point>) -> Self {
        Self {
            points,
            info_window: None,
            extra: PhpArray::new(),
            id: None,
        }
    }

    /// `fromArray($polyline)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without points, PHP's `TypeError` when
    /// a value is of the wrong type, the binding errors of `new
    /// self(...$polyline)`, and those of the nested objects.
    pub fn from_value(polyline: &Value) -> Result<Self, Error> {
        let polyline = args::array(&format!("{CLASS}::fromArray"), 1, "polyline", polyline)?;
        if !args::isset(polyline, "points") {
            return Err(Error::invalid_argument(
                "The \"points\" parameter is required.",
            ));
        }
        let points = path_from(&args::get(polyline, "points"))?;
        let info_window = if args::isset(polyline, "infoWindow") {
            Some(InfoWindow::from_value(&args::get(polyline, "infoWindow"))?)
        } else {
            None
        };
        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::required("points", CONVERTED),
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
            polyline,
        )?;
        Ok(Self {
            points,
            info_window,
            extra: args::array_value(&values[2]),
            id: args::string(&values[3]),
        })
    }
}

impl Element for Polyline {
    fn id(&self) -> Option<&PhpString> {
        self.id.as_ref()
    }

    /// `toArray()`.
    fn to_array(&self) -> PhpArray {
        php_array![
            "points" => path_array(&self.points),
            "infoWindow" => args::nullable(self.info_window.as_ref().map(InfoWindow::to_array)),
            "extra" => self.extra.clone(),
            "id" => args::nullable(self.id.clone()),
        ]
    }
}
