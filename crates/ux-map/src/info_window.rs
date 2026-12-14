//! Port of `Symfony\UX\Map\InfoWindow`: the window a map element opens.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/InfoWindow.php

use php_value::{PhpArray, PhpString, Value, php_array};

use crate::args::{self, CONVERTED, Param};
use crate::error::Error;
use crate::point::Point;

/// `InfoWindow::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\InfoWindow";

/// `final class InfoWindow`.
#[derive(Debug, Clone, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct InfoWindow {
    /// `$headerContent`.
    pub header_content: Option<PhpString>,
    /// `$content`.
    pub content: Option<PhpString>,
    /// `$position`.
    pub position: Option<Point>,
    /// `$opened`.
    pub opened: bool,
    /// `$autoClose`.
    pub auto_close: bool,
    /// `$extra`: data for the JavaScript side.
    pub extra: PhpArray,
}

impl Default for InfoWindow {
    /// `new InfoWindow()`.
    fn default() -> Self {
        Self {
            header_content: None,
            content: None,
            position: None,
            opened: false,
            auto_close: true,
            extra: PhpArray::new(),
        }
    }
}

impl InfoWindow {
    /// `new InfoWindow($headerContent)`.
    #[must_use]
    pub fn new(header_content: impl Into<PhpString>) -> Self {
        Self {
            header_content: Some(header_content.into()),
            ..Self::default()
        }
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        php_array![
            "headerContent" => args::nullable(self.header_content.clone()),
            "content" => args::nullable(self.content.clone()),
            "position" => args::nullable(self.position.map(Point::to_array)),
            "opened" => self.opened,
            "autoClose" => self.auto_close,
            "extra" => self.extra.clone(),
        ]
    }

    /// `fromArray($data)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when `$data` or a value is of the wrong type,
    /// the binding errors of `new self(...$data)`, and `Point`'s.
    pub fn from_value(data: &Value) -> Result<Self, Error> {
        let data = args::array(&format!("{CLASS}::fromArray"), 1, "data", data)?;
        let position = if args::isset(data, "position") {
            Some(Point::from_value(&args::get(data, "position"))?)
        } else {
            None
        };
        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::optional("headerContent", "?string", Value::Null),
                Param::optional("content", "?string", Value::Null),
                Param::optional(
                    "position",
                    if position.is_some() {
                        CONVERTED
                    } else {
                        "?Symfony\\UX\\Map\\Point"
                    },
                    Value::Null,
                ),
                Param::optional("opened", "bool", Value::Bool(false)),
                Param::optional("autoClose", "bool", Value::Bool(true)),
                Param::optional("extra", "array", Value::Array(PhpArray::new())),
            ],
            data,
        )?;
        Ok(Self {
            header_content: args::string(&values[0]),
            content: args::string(&values[1]),
            position,
            opened: values[3].is_truthy(),
            auto_close: values[4].is_truthy(),
            extra: args::array_value(&values[5]),
        })
    }
}
