//! Port of `Symfony\UX\Css\Engine\Preset\BaseTransforms` (internal): the
//! utility transforms of Panda's base preset
//! (packages/preset-base/src/utilities).
//!
//! The color-mix transforms are not listed: the preset config names the
//! property they mix.
//!
//! Upstream: symfony/ux-css src/Engine/Preset/BaseTransforms.php

use php_value::{PhpArray, Value, php_array};

use crate::engine::transform_args::TransformArgs;
use crate::engine::utilities::{Transform, Transforms, color_mix_styles};
use crate::engine::{js_value, property_name};
use crate::exception::Error;
use crate::php::ucfirst;

/// `SIBLINGS`.
const SIBLINGS: &str = "& > :not([hidden]) ~ :not([hidden])";

/// `GRADIENT_STOPS`.
const GRADIENT_STOPS: &str = "var(--gradient-via-stops, var(--gradient-position), var(--gradient-from) var(--gradient-from-position), var(--gradient-to) var(--gradient-to-position))";

/// `GRADIENT_VIA_STOPS`.
const GRADIENT_VIA_STOPS: &str = "var(--gradient-position), var(--gradient-from) var(--gradient-from-position), var(--gradient-via) var(--gradient-via-position), var(--gradient-to) var(--gradient-to-position)";

/// `CORNERS_BY_SIDE`.
const CORNERS_BY_SIDE: [(&str, [&str; 2]); 6] = [
    ("Top", ["TopLeft", "TopRight"]),
    ("Right", ["TopRight", "BottomRight"]),
    ("Bottom", ["BottomLeft", "BottomRight"]),
    ("Left", ["TopLeft", "BottomLeft"]),
    ("Start", ["StartStart", "EndStart"]),
    ("End", ["StartEnd", "EndEnd"]),
];

/// `FILTERS`, which `BACKDROP_FILTERS` has too.
const FILTERS: [&str; 8] = [
    "brightness",
    "contrast",
    "grayscale",
    "hueRotate",
    "invert",
    "saturate",
    "sepia",
    "blur",
];

/// `TRANSFORM_PROPERTIES`.
const TRANSFORM_PROPERTIES: [&str; 8] = [
    "rotateX",
    "rotateY",
    "rotateZ",
    "scaleX",
    "scaleY",
    "translateX",
    "translateY",
    "translateZ",
];

/// `WEBKIT_PREFIXED_PROPERTIES`.
const WEBKIT_PREFIXED_PROPERTIES: [&str; 10] = [
    "boxDecorationBreak",
    "backgroundClip",
    "appearance",
    "backfaceVisibility",
    "clipPath",
    "hyphens",
    "mask",
    "maskImage",
    "maskSize",
    "textSizeAdjust",
];

/// The transforms that set their value to other properties.
const ALIASES: [(&str, &[&str]); 19] = [
    ("focusRingOffset", &["--focus-ring-offset"]),
    ("focusRingWidth", &["--focus-ring-width"]),
    ("focusRingStyle", &["--focus-ring-style"]),
    ("boxSize", &["width", "height"]),
    ("fontSmoothing", &["WebkitFontSmoothing"]),
    ("textWrap", &["textWrap"]),
    ("gradientFromPosition", &["--gradient-from-position"]),
    ("gradientToPosition", &["--gradient-to-position"]),
    ("gradientViaPosition", &["--gradient-via-position"]),
    ("dropShadow", &["--drop-shadow"]),
    (
        "backdropFilter",
        &["WebkitBackdropFilter", "backdropFilter"],
    ),
    ("backdropOpacity", &["--backdrop-opacity"]),
    ("borderSpacingX", &["--border-spacing-x"]),
    ("borderSpacingY", &["--border-spacing-y"]),
    (
        "transitionTimingFunction",
        &["--transition-easing", "transitionTimingFunction"],
    ),
    (
        "transitionDuration",
        &["--transition-duration", "transitionDuration"],
    ),
    (
        "transitionProperty",
        &["--transition-prop", "transitionProperty"],
    ),
    ("scrollSnapStrictness", &["--scroll-snap-strictness"]),
    ("userSelect", &["WebkitUserSelect", "userSelect"]),
];

/// The transforms that set two properties of the siblings of an element:
/// the value, then `0px`.
const SIBLING_PROPERTIES: [(&str, [&str; 2]); 4] = [
    ("spaceX", ["marginInlineStart", "marginInlineEnd"]),
    ("spaceY", ["marginTop", "marginBottom"]),
    (
        "divideX",
        ["borderInlineStartWidth", "borderInlineEndWidth"],
    ),
    ("divideY", ["borderTopWidth", "borderBottomWidth"]),
];

/// The transforms with a function of their own.
const FUNCTIONS: [(&str, Function); 19] = [
    ("float", |value, _| Ok(Some(float(value)))),
    ("hideFrom", |value, args| hide(value, args, "", "min")),
    ("hideBelow", |value, args| hide(value, args, "Down", "max")),
    ("outline", |value, _| {
        Ok(Some(if text(value) == Some("none") {
            php_array! { "outline" => "2px solid transparent", "outlineOffset" => "2px" }
        } else {
            php_array! { "outline" => value.clone() }
        }))
    }),
    ("focusRing", |value, _| {
        Ok(Some(focus_ring("&:is(:focus, [data-focus])", value)))
    }),
    ("focusVisibleRing", |value, _| {
        Ok(Some(focus_ring(
            "&:is(:focus-visible, [data-focus-visible])",
            value,
        )))
    }),
    ("divideColor", |value, args| {
        let styles = color_mix_styles("borderColor", value, args)?;
        Ok(Some(php_array! { SIBLINGS => styles }))
    }),
    ("divideStyle", |value, _| {
        Ok(Some(php_array! {
            SIBLINGS => php_array! { "borderStyle" => value.clone() },
        }))
    }),
    ("truncate", |value, _| {
        Ok(js_value::is_truthy(value).then(|| {
            php_array! {
                "overflow" => "hidden",
                "textOverflow" => "ellipsis",
                "whiteSpace" => "nowrap",
            }
        }))
    }),
    ("lineClamp", |value, _| {
        Ok(Some(if text(value) == Some("none") {
            php_array! { "WebkitLineClamp" => "unset" }
        } else {
            php_array! {
                "overflow" => "hidden",
                "display" => "-webkit-box",
                "WebkitLineClamp" => value.clone(),
                "WebkitBoxOrient" => "vertical",
            }
        }))
    }),
    ("backgroundGradient", |value, args| {
        linear_gradient(value, args).map(Some)
    }),
    ("backgroundLinear", |value, args| {
        linear_gradient(value, args).map(Some)
    }),
    ("backgroundRadial", radial_gradient),
    ("backgroundConic", |value, _| {
        Ok(Some(php_array! {
            "--gradient-stops" => GRADIENT_STOPS,
            "--gradient-position" => value.clone(),
            "backgroundImage" => "conic-gradient(var(--gradient-stops))",
        }))
    }),
    ("textGradient", |value, args| {
        let mut styles = linear_gradient(value, args)?;
        styles.insert("WebkitBackgroundClip", Value::from("text"));
        styles.insert("color", Value::from("transparent"));
        Ok(Some(styles))
    }),
    ("gradientVia", |value, args| {
        let mut styles = color_mix_styles("--gradient-via", value, args)?;
        styles.insert("--gradient-stops", Value::from("var(--gradient-via-stops)"));
        styles.insert("--gradient-via-stops", Value::from(GRADIENT_VIA_STOPS));
        Ok(Some(styles))
    }),
    ("transition", |value, _| Ok(Some(transition(value)))),
    ("scrollbar", |value, _| Ok(scrollbar(value))),
    ("srOnly", |value, _| {
        Ok(sr_only(&js_value::to_string(value)?))
    }),
];

/// A transform that holds no data.
type Function = fn(&Value, &TransformArgs<'_>) -> Result<Option<PhpArray>, Error>;

/// `all()`.
#[must_use]
pub fn all() -> Transforms {
    let mut transforms = Transforms::new();
    for (property, function) in FUNCTIONS {
        transforms.insert(property.to_owned(), Box::new(function));
    }
    transforms.insert("debug".to_owned(), Box::new(debug));
    for (property, aliases) in ALIASES {
        transforms.insert(
            property.to_owned(),
            set_all(aliases.iter().map(|alias| (*alias).to_owned()).collect()),
        );
    }
    for (property, [first, second]) in SIBLING_PROPERTIES {
        transforms.insert(
            property.to_owned(),
            Box::new(move |value, _| {
                let styles = php_array! { first => value.clone(), second => "0px" };
                Ok(Some(php_array! { SIBLINGS => styles }))
            }),
        );
    }
    for (side, corners) in CORNERS_BY_SIDE {
        transforms.insert(
            format!("border{side}Radius"),
            set_all(
                corners
                    .iter()
                    .map(|corner| format!("border{corner}Radius"))
                    .collect(),
            ),
        );
    }
    for filter in FILTERS {
        transforms.insert(filter.to_owned(), filter_transform("--", filter));
        transforms.insert(
            format!("backdrop{}", ucfirst(filter)),
            filter_transform("--backdrop-", filter),
        );
    }
    for property in TRANSFORM_PROPERTIES {
        let variable = format!("--{}", property_name::hyphenate(property));
        transforms.insert(property.to_owned(), set_all(vec![variable]));
    }
    for property in WEBKIT_PREFIXED_PROPERTIES {
        let prefixed = format!("Webkit{}", ucfirst(property));
        transforms.insert(
            property.to_owned(),
            set_all(vec![property.to_owned(), prefixed]),
        );
    }
    transforms
}

/// The transform that gives its value to each property.
fn set_all(properties: Vec<String>) -> Transform {
    Box::new(move |value, _| {
        let mut styles = PhpArray::new();
        for property in &properties {
            styles.insert(property.as_str(), value.clone());
        }
        Ok(Some(styles))
    })
}

/// `filter()`.
fn filter_transform(prefix: &str, function: &str) -> Transform {
    let name = property_name::hyphenate(function);
    let variable = format!("{prefix}{name}");
    Box::new(move |value, _| {
        let call = format!("{name}({})", js_value::to_string(value)?);
        Ok(Some(php_array! { variable.as_str() => call }))
    })
}

/// The value, when it is a string.
fn text(value: &Value) -> Option<&str> {
    value.as_string()?.to_str()
}

/// `float`.
fn float(value: &Value) -> PhpArray {
    let (float, opposite) = match text(value) {
        Some("start") => ("left", "right"),
        Some("end") => ("right", "left"),
        _ => return php_array! { "float" => value.clone() },
    };
    php_array! {
        "float" => float,
        "[dir=\"rtl\"] &" => php_array! { "float" => opposite },
    }
}

/// `hideFrom` and `hideBelow`.
fn hide(
    value: &Value,
    args: &TransformArgs<'_>,
    suffix: &str,
    limit: &str,
) -> Result<Option<PhpArray>, Error> {
    let breakpoint = js_value::to_string(args.raw)?;
    let query = if args.has_token(&format!("breakpoints.{breakpoint}")) {
        format!("@breakpoint {breakpoint}{suffix}")
    } else {
        let width = js_value::to_string(value)?;
        format!("@media screen and ({limit}-width: {width})")
    };
    Ok(Some(php_array! {
        query => php_array! { "display" => "none" },
    }))
}

/// `transition`.
fn transition(value: &Value) -> PhpArray {
    // `TRANSITIONS`
    let properties = match text(value) {
        Some("all") => "all",
        Some("common") => {
            "color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, opacity, box-shadow, transform, filter, backdrop-filter"
        }
        Some("size") => "width, height, min-width, max-width, min-height, max-height",
        Some("position") => "left, right, top, bottom, inset, inset-inline, inset-block",
        Some("background") => "background, background-color, background-image, background-position",
        Some("colors") => {
            "color, background-color, border-color, outline-color, text-decoration-color, fill, stroke"
        }
        Some("opacity") => "opacity",
        Some("shadow") => "box-shadow",
        Some("transform") => "transform",
        _ => return php_array! { "transition" => value.clone() },
    };
    php_array! {
        "transitionProperty" => format!("var(--transition-prop, {properties})"),
        "transitionTimingFunction" => "var(--transition-easing, cubic-bezier(0.4, 0, 0.2, 1))",
        "transitionDuration" => "var(--transition-duration, 150ms)",
    }
}

/// `scrollbar`.
fn scrollbar(value: &Value) -> Option<PhpArray> {
    let (width, display) = match text(value) {
        Some("visible") => ("auto", "block"),
        Some("hidden") => ("none", "none"),
        _ => return None,
    };
    Some(php_array! {
        "msOverflowStyle" => width,
        "scrollbarWidth" => width,
        "&::-webkit-scrollbar" => php_array! { "display" => display },
    })
}

/// `SR_ONLY`.
fn sr_only(value: &str) -> Option<PhpArray> {
    match value {
        "true" => Some(php_array! {
            "position" => "absolute",
            "width" => "1px",
            "height" => "1px",
            "padding" => "0",
            "margin" => "-1px",
            "overflow" => "hidden",
            "clip" => "rect(0, 0, 0, 0)",
            "whiteSpace" => "nowrap",
            "borderWidth" => "0",
        }),
        "false" => Some(php_array! {
            "position" => "static",
            "width" => "auto",
            "height" => "auto",
            "padding" => "0",
            "margin" => "0",
            "overflow" => "visible",
            "clip" => "auto",
            "whiteSpace" => "normal",
        }),
        _ => None,
    }
}

/// `debug`.
#[expect(clippy::unnecessary_wraps, reason = "the signature of a transform")]
fn debug(value: &Value, _args: &TransformArgs<'_>) -> Result<Option<PhpArray>, Error> {
    Ok(js_value::is_truthy(value).then(|| {
        php_array! {
            "outline" => "1px solid blue !important",
            "&>*" => php_array! { "outline" => "1px solid red !important" },
        }
    }))
}

/// `focusRing()`.
fn focus_ring(selector: &str, value: &Value) -> PhpArray {
    let ring = match text(value) {
        Some("inside") => php_array! {
            "outlineOffset" => "0px",
            "outlineWidth" => "var(--focus-ring-width, 1px)",
            "outlineColor" => "var(--focus-ring-color)",
            "outlineStyle" => "var(--focus-ring-style, solid)",
            "borderColor" => "var(--focus-ring-color)",
        },
        Some("outside") => php_array! {
            "outlineWidth" => "var(--focus-ring-width, 2px)",
            "outlineOffset" => "var(--focus-ring-offset, 2px)",
            "outlineStyle" => "var(--focus-ring-style, solid)",
            "outlineColor" => "var(--focus-ring-color)",
        },
        Some("mixed") => php_array! {
            "outlineOffset" => "0px",
            "outlineWidth" => "var(--focus-ring-width, 3px)",
            "outlineStyle" => "var(--focus-ring-style, solid)",
            "outlineColor" => "color-mix(in srgb, var(--focus-ring-color), transparent 60%)",
            "borderColor" => "var(--focus-ring-color)",
        },
        Some("none") => php_array! { "outline" => "none" },
        _ => return PhpArray::new(),
    };
    php_array! {
        "--focus-ring-color" => "var(--focus-ring-color-prop, var(--global-color-focus-ring, #005FCC))",
        selector => ring,
    }
}

/// `linearGradient()`.
fn linear_gradient(value: &Value, args: &TransformArgs<'_>) -> Result<PhpArray, Error> {
    if let Some(token) = gradient_token(args)? {
        return Ok(php_array! { "backgroundImage" => token });
    }
    // `LINEAR_GRADIENT_DIRECTIONS`
    let direction = match text(args.raw) {
        Some("to-t") => "to top",
        Some("to-tr") => "to top right",
        Some("to-r") => "to right",
        Some("to-br") => "to bottom right",
        Some("to-b") => "to bottom",
        Some("to-bl") => "to bottom left",
        Some("to-l") => "to left",
        Some("to-tl") => "to top left",
        _ => return Ok(php_array! { "backgroundImage" => value.clone() }),
    };
    Ok(php_array! {
        "--gradient-stops" => GRADIENT_STOPS,
        "--gradient-position" => direction,
        "backgroundImage" => "linear-gradient(var(--gradient-stops))",
    })
}

/// `backgroundRadial`.
fn radial_gradient(value: &Value, args: &TransformArgs<'_>) -> Result<Option<PhpArray>, Error> {
    if let Some(token) = gradient_token(args)? {
        return Ok(Some(php_array! { "backgroundImage" => token }));
    }
    let position = js_value::to_string(value)?;
    Ok(Some(php_array! {
        "--gradient-stops" => GRADIENT_STOPS,
        "--gradient-position" => value.clone(),
        "backgroundImage" => format!("radial-gradient(var(--gradient-stops,{position}))"),
    }))
}

/// `gradientToken()`.
fn gradient_token<'a>(args: &TransformArgs<'a>) -> Result<Option<&'a str>, Error> {
    let name = js_value::to_string(args.raw)?;
    Ok(args
        .token(&format!("gradients.{name}"))
        .filter(|token| !token.is_empty()))
}
