//! Port of `Symfony\UX\Css\Engine\ResetCss` (internal): Panda's
//! `generateResetCss()`
//! (packages/generator/src/artifacts/css/reset-css.ts), the content of the
//! reset layer.
//!
//! Upstream: symfony/ux-css src/Engine/ResetCss.php

use php_value::{PhpArray, Value, php_array};

use crate::engine::css::Root;
use crate::engine::grouped_styles::GroupedStyles;
use crate::engine::{js_value, selectors};
use crate::exception::Error;
use crate::php;

/// `FONT_FALLBACK`.
const FONT_FALLBACK: &str = "ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, 'Noto Sans', sans-serif, 'Apple Color Emoji', 'Segoe UI Emoji', 'Segoe UI Symbol', 'Noto Color Emoji'";

/// `FONT_MONO_FALLBACK`.
const FONT_MONO_FALLBACK: &str =
    "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, 'Liberation Mono', 'Courier New'";

/// `new ResetCss($styles, $preflight)` and its `nodes()`: `preflight` is
/// Panda's option, a boolean or an array of `scope` and `level`.
pub fn nodes(styles: &GroupedStyles<'_>, preflight: &Value) -> Result<Root, Error> {
    let empty = PhpArray::new();
    let options = preflight.as_array().unwrap_or(&empty);
    let scope = php::get_text(options, "scope")?.unwrap_or_default();
    let level = php::get_text(options, "level")?.unwrap_or("parent");
    let selector = match level {
        _ if scope.is_empty() => String::new(),
        "parent" => format!("{scope} "),
        "element" => format!("&{scope}"),
        _ => String::new(),
    };

    let root_selector = if scope.is_empty() {
        "html, :host"
    } else {
        scope
    };
    let mut reset = php_array! {
        root_selector => Value::Array(php_array! {
            "lineHeight" => "1.5",
            "--font-fallback" => FONT_FALLBACK,
            "WebkitTextSizeAdjust" => "100%",
            "WebkitFontSmoothing" => "antialiased",
            "MozOsxFontSmoothing" => "grayscale",
            "MozTabSize" => "[4]",
            "tabSize" => "[4]",
            "fontFamily" => "var(--global-font-body, var(--font-fallback))",
            "WebkitTapHighlightColor" => "transparent",
        }),
    };
    let scoped = scoped();
    if level == "element" {
        for (key, style) in &scoped {
            let key = js_value::key_text(key)?;
            match selectors::extract_trailing_pseudos(&key) {
                (None, _) => reset.insert(
                    &*key,
                    Value::Array(php_array! { selector.as_str() => style.clone() }),
                ),
                // "::selection.pd-reset" is not a selector: the scope goes
                // before the pseudo-element
                (Some(trailing), rebuilt) => {
                    reset.insert(format!("{scope} {rebuilt}{trailing}"), style.clone());
                }
            }
        }
    } else if selector.is_empty() {
        for (key, style) in &scoped {
            reset.insert(key.clone(), style.clone());
        }
    } else {
        reset.insert(selector, Value::Array(scoped));
    }
    styles.serialize(&reset)
}

/// `scoped()`.
#[expect(clippy::too_many_lines, reason = "one array of styles")]
fn scoped() -> PhpArray {
    php_array! {
        "*, ::before, ::after, ::backdrop, ::file-selector-button" => php_array! {
            "margin" => "0px",
            "padding" => "0px",
            "boxSizing" => "border-box",
            "borderWidth" => "0px",
            "borderStyle" => "solid",
            "borderColor" => "var(--global-color-border, currentcolor)",
        },
        "hr" => php_array! {
            "height" => "0px",
            "color" => "inherit",
            "borderTopWidth" => "1px",
        },
        "body" => php_array! {
            "height" => "100%",
            "lineHeight" => "inherit",
        },
        "img" => php_array! {
            "borderStyle" => "none",
        },
        "img, svg, video, canvas, audio, iframe, embed, object" => php_array! {
            "display" => "block",
            "verticalAlign" => "middle",
        },
        "img, video" => php_array! {
            "maxWidth" => "100%",
            "height" => "auto",
        },
        "h1, h2, h3, h4, h5, h6" => php_array! {
            "fontSize" => "inherit",
            "fontWeight" => "inherit",
            "textWrap" => "balance",
        },
        "p, h1, h2, h3, h4, h5, h6" => php_array! {
            "overflowWrap" => "break-word",
        },
        "ol, ul, menu" => php_array! {
            "listStyle" => "none",
        },
        "button, input:where([type='button'], [type='reset'], [type='submit']), ::file-selector-button" => php_array! {
            "appearance" => "button",
        },
        "button, input, optgroup, select, textarea, ::file-selector-button" => php_array! {
            "font" => "inherit",
            "fontFeatureSettings" => "inherit",
            "fontVariationSettings" => "inherit",
            "letterSpacing" => "inherit",
            "color" => "inherit",
            "background" => "transparent",
        },
        "::placeholder" => php_array! {
            "opacity" => 1_i64,
            "--placeholder-fallback" => "rgba(0, 0, 0, 0.5)",
            "color" => "var(--global-color-placeholder, var(--placeholder-fallback))",
            "@supports (not (-webkit-appearance: -apple-pay-button)) or (contain-intrinsic-size: 1px)" => php_array! {
                "--placeholder-fallback" => "color-mix(in oklab, currentcolor 50%, transparent)",
            },
        },
        "::selection" => php_array! {
            "backgroundColor" => "var(--global-color-selection, rgba(0, 115, 255, 0.3))",
        },
        "textarea" => php_array! {
            "resize" => "vertical",
        },
        "table" => php_array! {
            "textIndent" => "0px",
            "borderColor" => "inherit",
            "borderCollapse" => "collapse",
        },
        "summary" => php_array! {
            "display" => "list-item",
        },
        "small" => php_array! {
            "fontSize" => "80%",
        },
        "sub, sup" => php_array! {
            "fontSize" => "75%",
            "lineHeight" => 0_i64,
            "position" => "relative",
            "verticalAlign" => "baseline",
        },
        "sub" => php_array! {
            "bottom" => "-0.25em",
        },
        "sup" => php_array! {
            "top" => "-0.5em",
        },
        "dialog" => php_array! {
            "padding" => "0px",
        },
        "a" => php_array! {
            "color" => "inherit",
            "textDecoration" => "inherit",
        },
        "abbr:where([title])" => php_array! {
            "textDecoration" => "underline dotted",
        },
        "b, strong" => php_array! {
            "fontWeight" => "bolder",
        },
        "code, kbd, samp, pre" => php_array! {
            "--font-mono-fallback" => FONT_MONO_FALLBACK,
            "fontFamily" => "var(--global-font-mono, var(--font-mono-fallback))",
            "fontSize" => "1em",
            "fontFeatureSettings" => "normal",
            "fontVariationSettings" => "normal",
        },
        "progress" => php_array! {
            "verticalAlign" => "baseline",
        },
        "::-webkit-search-decoration, ::-webkit-search-cancel-button" => php_array! {
            "WebkitAppearance" => "none",
        },
        "::-webkit-inner-spin-button, ::-webkit-outer-spin-button" => php_array! {
            "height" => "auto",
        },
        ":-moz-ui-invalid" => php_array! {
            "boxShadow" => "none",
        },
        ":-moz-focusring" => php_array! {
            "outline" => "auto",
        },
        "[hidden]:where(:not([hidden='until-found']))" => php_array! {
            "display" => "none !important",
        },
    }
}
