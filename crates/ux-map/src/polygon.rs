//! Port of `Symfony\UX\Map\Polygon`: a polygon, of one path of points or
//! of several (a polygon with holes).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Polygon.php

use php_value::{Key, PhpArray, PhpString, Value, php_array};

use crate::args::{self, CONVERTED, Param};
use crate::element::Element;
use crate::error::Error;
use crate::info_window::InfoWindow;
use crate::point::Point;

/// `Polygon::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Polygon";

/// `$points`: a list of points, or a list of paths (lists of points).
#[derive(Debug, Clone, PartialEq)]
pub enum Points {
    /// `array<Point>`.
    Path(Vec<Point>),
    /// `array<array<Point>>`.
    Paths(Vec<Vec<Point>>),
}

impl Points {
    /// The points' arrays, as `toArray()` gives them.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        match self {
            Self::Path(points) => path_array(points),
            Self::Paths(paths) => {
                PhpArray::list(paths.iter().map(|path| Value::Array(path_array(path))))
            }
        }
    }
}

/// `array_map(static fn (Point $point) => $point->toArray(), $points)`.
pub(crate) fn path_array(points: &[Point]) -> PhpArray {
    PhpArray::list(points.iter().map(|p| Value::Array(p.to_array())))
}

/// `array_map(Point::fromArray(...), $points)`.
pub(crate) fn path_from(points: &Value) -> Result<Vec<Point>, Error> {
    let points = args::array("array_map", 2, "array", points)?;
    points.iter().map(|(_, p)| Point::from_value(p)).collect()
}

/// `final class Polygon implements Element`.
#[derive(Debug, Clone, PartialEq)]
pub struct Polygon {
    /// `$points`.
    pub points: Points,
    /// `$infoWindow`.
    pub info_window: Option<InfoWindow>,
    /// `$extra`: data for the JavaScript side.
    pub extra: PhpArray,
    /// `$id`.
    pub id: Option<PhpString>,
}

impl Polygon {
    /// `new Polygon($points)`.
    #[must_use]
    pub fn new(points: Points) -> Self {
        Self {
            points,
            info_window: None,
            extra: PhpArray::new(),
            id: None,
        }
    }

    /// `fromArray($polygon)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without points, PHP's `TypeError` when
    /// a value is of the wrong type, the binding errors of `new
    /// self(...$polygon)`, and those of the nested objects.
    pub fn from_value(polygon: &Value) -> Result<Self, Error> {
        let polygon = args::array(&format!("{CLASS}::fromArray"), 1, "polygon", polygon)?;
        if !args::isset(polygon, "points") {
            return Err(Error::invalid_argument(
                "The \"points\" parameter is required.",
            ));
        }
        let raw = args::get(polygon, "points");
        let first = match &raw {
            Value::Array(points) => points.get(&Key::Int(0)).cloned(),
            _ => None,
        };
        let single = matches!(&first, Some(Value::Array(p)) if args::isset(p, "lat") && args::isset(p, "lng"));
        let points = if single {
            Points::Path(path_from(&raw)?)
        } else {
            let paths = args::array("array_map", 2, "array", &raw)?;
            let mut out = Vec::new();
            for (_, path) in paths.iter() {
                let path = args::array(&format!("{CLASS}::{{closure}}"), 1, "points", path)?;
                out.push(
                    path.iter()
                        .map(|(_, p)| Point::from_value(p))
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
            Points::Paths(out)
        };
        let info_window = if args::isset(polygon, "infoWindow") {
            Some(InfoWindow::from_value(&args::get(polygon, "infoWindow"))?)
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
            polygon,
        )?;
        Ok(Self {
            points,
            info_window,
            extra: args::array_value(&values[2]),
            id: args::string(&values[3]),
        })
    }
}

impl Element for Polygon {
    fn id(&self) -> Option<&PhpString> {
        self.id.as_ref()
    }

    /// `toArray()`.
    fn to_array(&self) -> PhpArray {
        php_array![
            "points" => self.points.to_array(),
            "infoWindow" => args::nullable(self.info_window.as_ref().map(InfoWindow::to_array)),
            "extra" => self.extra.clone(),
            "id" => args::nullable(self.id.clone()),
        ]
    }
}
