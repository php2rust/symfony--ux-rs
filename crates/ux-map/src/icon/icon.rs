//! Port of `Symfony\UX\Map\Icon\Icon` and its subclasses `UrlIcon`,
//! `SvgIcon` and `UxIcon`, with `IconType`: one Rust type, [`Icon`],
//! whose [`IconType`] says which subclass it is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Icon/Icon.php src/Icon/IconType.php src/Icon/UrlIcon.php src/Icon/SvgIcon.php src/Icon/UxIcon.php

use php_value::{PhpArray, PhpString, Value, php_array};

use crate::args;
use crate::error::Error;

/// `Icon::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Icon\\Icon";
/// `UrlIcon::class`.
pub const URL_ICON: &str = "Symfony\\UX\\Map\\Icon\\UrlIcon";
/// `SvgIcon::class`.
pub const SVG_ICON: &str = "Symfony\\UX\\Map\\Icon\\SvgIcon";
/// `UxIcon::class`.
pub const UX_ICON: &str = "Symfony\\UX\\Map\\Icon\\UxIcon";

/// `enum IconType: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconType {
    /// `Url = 'url'`.
    Url,
    /// `Svg = 'svg'`.
    Svg,
    /// `UxIcon = 'ux-icon'`.
    UxIcon,
}

impl IconType {
    /// `->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Url => "url",
            Self::Svg => "svg",
            Self::UxIcon => "ux-icon",
        }
    }
}

/// `abstract class Icon`, as one of its subclasses: a URL (`UrlIcon`),
/// SVG markup (`SvgIcon`) or the name of a UX icon (`UxIcon`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    r#type: IconType,
    width: i64,
    height: i64,
    /// `$url`, `$html` or `$name`.
    value: PhpString,
}

impl Icon {
    /// `Icon::url($url)`.
    #[must_use]
    pub fn url(url: impl Into<PhpString>) -> Self {
        Self::new(IconType::Url, url.into(), 24, 24)
    }

    /// `Icon::svg($html)`.
    #[must_use]
    pub fn svg(html: impl Into<PhpString>) -> Self {
        Self::new(IconType::Svg, html.into(), 24, 24)
    }

    /// `Icon::ux($name)`.
    #[must_use]
    pub fn ux(name: impl Into<PhpString>) -> Self {
        Self::new(IconType::UxIcon, name.into(), 24, 24)
    }

    const fn new(r#type: IconType, value: PhpString, width: i64, height: i64) -> Self {
        Self {
            r#type,
            width,
            height,
            value,
        }
    }

    /// The icon's type (which subclass it is).
    #[must_use]
    pub const fn icon_type(&self) -> IconType {
        self.r#type
    }

    /// `$icon::class`.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self.r#type {
            IconType::Url => URL_ICON,
            IconType::Svg => SVG_ICON,
            IconType::UxIcon => UX_ICON,
        }
    }

    /// `width($width)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` for an `SvgIcon`.
    pub fn width(mut self, width: i64) -> Result<Self, Error> {
        if self.r#type == IconType::Svg {
            return Err(Error::new(
                "LogicException",
                "Unable to configure the SvgIcon width, please configure it in the HTML with the \"width\" attribute on the root element instead.",
            ));
        }
        self.width = width;
        Ok(self)
    }

    /// `height($height)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` for an `SvgIcon`.
    pub fn height(mut self, height: i64) -> Result<Self, Error> {
        if self.r#type == IconType::Svg {
            return Err(Error::new(
                "LogicException",
                "Unable to configure the SvgIcon height, please configure it in the HTML with the \"height\" attribute on the root element instead.",
            ));
        }
        self.height = height;
        Ok(self)
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        let mut array = php_array![
            "type" => self.r#type.value(),
            "width" => self.width,
            "height" => self.height,
        ];
        let key = match self.r#type {
            IconType::Url => "url",
            IconType::Svg => "html",
            IconType::UxIcon => "name",
        };
        array.insert(key, Value::String(self.value.clone()));
        array
    }

    /// `Icon::fromArray($data)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown type, PHP's `TypeError`
    /// when `$data` or a value is of the wrong type.
    pub fn from_value(data: &Value) -> Result<Self, Error> {
        let data = args::array(&format!("{CLASS}::fromArray"), 1, "data", data)?;
        let r#type = args::get(data, "type");
        let matches = |t: IconType| matches!(&r#type, Value::String(s) if s.as_bytes() == t.value().as_bytes());
        if matches(IconType::Url) {
            Self::sized(URL_ICON, IconType::Url, "url", data)
        } else if matches(IconType::Svg) {
            let html = args::typed(
                &format!("{SVG_ICON}::__construct"),
                1,
                "html",
                "string",
                &args::get(data, "html"),
            )?;
            Ok(Self::new(
                IconType::Svg,
                args::string(&html).unwrap_or_default(),
                24,
                24,
            ))
        } else if matches(IconType::UxIcon) {
            Self::sized(UX_ICON, IconType::UxIcon, "name", data)
        } else {
            let given = r#type
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            Err(Error::invalid_argument(format!(
                "Invalid icon type {given}."
            )))
        }
    }

    /// `UrlIcon::fromArray()` and `UxIcon::fromArray()`: `new self($key:
    /// $data[$key], width: $data['width'], height: $data['height'])`.
    fn sized(class: &str, r#type: IconType, key: &str, data: &PhpArray) -> Result<Self, Error> {
        let function = format!("{class}::__construct");
        let value = args::typed(&function, 1, key, "string", &args::get(data, key))?;
        let width = args::typed(&function, 2, "width", "int", &args::get(data, "width"))?;
        let height = args::typed(&function, 3, "height", "int", &args::get(data, "height"))?;
        Ok(Self::new(
            r#type,
            args::string(&value).unwrap_or_default(),
            int(&width),
            int(&height),
        ))
    }
}

/// The int of a value `typed()` coerced to `int`.
const fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        _ => 0,
    }
}
