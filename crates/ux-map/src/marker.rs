//! Port of `Symfony\UX\Map\Marker`: a marker on the map.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Marker.php

use php_value::{PhpArray, PhpString, Value, php_array};

use crate::args::{self, CONVERTED, Param};
use crate::element::Element;
use crate::error::Error;
use crate::icon::Icon;
use crate::info_window::InfoWindow;
use crate::point::Point;

/// `Marker::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Marker";

/// `final class Marker implements Element`.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    /// `$position`.
    pub position: Point,
    /// `$title`.
    pub title: Option<PhpString>,
    /// `$infoWindow`.
    pub info_window: Option<InfoWindow>,
    /// `$extra`: data for the JavaScript side.
    pub extra: PhpArray,
    /// `$id`.
    pub id: Option<PhpString>,
    /// `$icon`.
    pub icon: Option<Icon>,
}

impl Marker {
    /// `new Marker($position)`.
    #[must_use]
    pub fn new(position: Point) -> Self {
        Self {
            position,
            title: None,
            info_window: None,
            extra: PhpArray::new(),
            id: None,
            icon: None,
        }
    }

    /// `fromArray($marker)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without a position, PHP's `TypeError`
    /// when a value is of the wrong type, the binding errors of `new
    /// self(...$marker)`, and those of the nested objects.
    pub fn from_value(marker: &Value) -> Result<Self, Error> {
        let marker = args::array(&format!("{CLASS}::fromArray"), 1, "marker", marker)?;
        if !args::isset(marker, "position") {
            return Err(Error::invalid_argument(
                "The \"position\" parameter is required.",
            ));
        }
        let position = Point::from_value(&args::get(marker, "position"))?;
        let info_window = if args::isset(marker, "infoWindow") {
            Some(InfoWindow::from_value(&args::get(marker, "infoWindow"))?)
        } else {
            None
        };
        let icon = if args::isset(marker, "icon") {
            Some(Icon::from_value(&args::get(marker, "icon"))?)
        } else {
            None
        };
        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::required("position", CONVERTED),
                Param::optional("title", "?string", Value::Null),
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
                Param::optional(
                    "icon",
                    if icon.is_some() {
                        CONVERTED
                    } else {
                        "?Symfony\\UX\\Map\\Icon\\Icon"
                    },
                    Value::Null,
                ),
            ],
            marker,
        )?;
        Ok(Self {
            position,
            title: args::string(&values[1]),
            info_window,
            extra: args::array_value(&values[3]),
            id: args::string(&values[4]),
            icon,
        })
    }
}

impl Element for Marker {
    fn id(&self) -> Option<&PhpString> {
        self.id.as_ref()
    }

    /// `toArray()`.
    fn to_array(&self) -> PhpArray {
        php_array![
            "position" => self.position.to_array(),
            "title" => args::nullable(self.title.clone()),
            "infoWindow" => args::nullable(self.info_window.as_ref().map(InfoWindow::to_array)),
            "icon" => args::nullable(self.icon.as_ref().map(Icon::to_array)),
            "extra" => self.extra.clone(),
            "id" => args::nullable(self.id.clone()),
        ]
    }
}
