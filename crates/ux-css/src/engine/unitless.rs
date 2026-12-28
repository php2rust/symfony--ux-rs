//! Port of `Symfony\UX\Css\Engine\Unitless` (internal): Panda's unitless
//! properties (packages/core/src/unitless.ts), whose numbers stay without
//! `px`.
//!
//! Upstream: symfony/ux-css src/Engine/Unitless.php

use crate::engine::property_name;

/// `PROPERTIES`.
const PROPERTIES: [&str; 48] = [
    "animationIterationCount",
    "aspectRatio",
    "borderImageOutset",
    "borderImageSlice",
    "borderImageWidth",
    "boxFlex",
    "boxFlexGroup",
    "boxOrdinalGroup",
    "columnCount",
    "columns",
    "flex",
    "flexGrow",
    "flexPositive",
    "flexShrink",
    "flexNegative",
    "flexOrder",
    "gridRow",
    "gridRowEnd",
    "gridRowSpan",
    "gridRowStart",
    "gridColumn",
    "gridColumnEnd",
    "gridColumnSpan",
    "gridColumnStart",
    "msGridRow",
    "msGridRowSpan",
    "msGridColumn",
    "msGridColumnSpan",
    "fontWeight",
    "lineClamp",
    "lineHeight",
    "opacity",
    "order",
    "orphans",
    "scale",
    "tabSize",
    "widows",
    "zIndex",
    "zoom",
    "WebkitLineClamp",
    "fillOpacity",
    "floodOpacity",
    "stopOpacity",
    "strokeDasharray",
    "strokeDashoffset",
    "strokeMiterlimit",
    "strokeOpacity",
    "strokeWidth",
];

/// `has()`: a property of the list, camel case or hyphenated.
#[must_use]
pub fn has(property: &str) -> bool {
    PROPERTIES
        .iter()
        .any(|name| *name == property || property_name::to_css(name) == property)
}
