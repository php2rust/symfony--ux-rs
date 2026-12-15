//! `RenderOptions`: how to render one image.
//!
//! Upstream: symfony/ux-image src/Renderer/RenderOptions.php

use php_value::{PhpArray, Value};

use crate::exception::Error;
use crate::fit::Fit;
use crate::layout::Layout;
use crate::php::scalar_string;

/// The constructor's named arguments, with PHP's defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptionsArgs {
    /// `$layout`.
    pub layout: Layout,
    /// `$width`.
    pub width: Option<i64>,
    /// `$height`.
    pub height: Option<i64>,
    /// `$fit`.
    pub fit: Option<Fit>,
    /// `$format`.
    pub format: Option<String>,
    /// `$quality`.
    pub quality: Option<i64>,
    /// `$priority`.
    pub priority: bool,
    /// `$objectFit`.
    pub object_fit: Option<String>,
    /// PHP `?array`: each entry must be a positive int.
    pub breakpoints: Option<Vec<Value>>,
    /// `$operations`.
    pub operations: PhpArray,
    /// The name of a `ux_image.presets` entry, applied by the renderer.
    pub preset: Option<String>,
}

impl Default for RenderOptionsArgs {
    fn default() -> Self {
        Self {
            layout: Layout::Constrained,
            width: None,
            height: None,
            fit: None,
            format: None,
            quality: None,
            priority: false,
            object_fit: None,
            breakpoints: None,
            operations: PhpArray::new(),
            preset: None,
        }
    }
}

/// `final class RenderOptions`.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    /// `$layout`.
    pub layout: Layout,
    /// `$width`.
    pub width: Option<i64>,
    /// `$height`.
    pub height: Option<i64>,
    /// `$fit`.
    pub fit: Option<Fit>,
    /// `$format`.
    pub format: Option<String>,
    /// `$quality`.
    pub quality: Option<i64>,
    /// `$priority`.
    pub priority: bool,
    /// `$objectFit`.
    pub object_fit: Option<String>,
    /// Ascending, deduplicated.
    pub breakpoints: Option<Vec<i64>>,
    /// `$operations`.
    pub operations: PhpArray,
    /// `$preset`.
    pub preset: Option<String>,
}

impl RenderOptions {
    /// `new RenderOptions(...)`.
    pub fn new(args: RenderOptionsArgs) -> Result<Self, Error> {
        for (name, value) in [("width", args.width), ("height", args.height)] {
            if let Some(value) = value.filter(|value| *value < 1) {
                return Err(Error::invalid_argument(format!(
                    "The \"{name}\" option must be a positive integer, {value} given."
                )));
            }
        }
        let breakpoints = match &args.breakpoints {
            None => None,
            Some(given) => {
                let mut list = Vec::new();
                for breakpoint in given {
                    match breakpoint {
                        Value::Int(value) if *value >= 1 => list.push(*value),
                        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                            return Err(Self::invalid_breakpoint(&scalar_string(breakpoint)));
                        }
                        other => return Err(Self::invalid_breakpoint(&other.debug_type())),
                    }
                }
                list.sort_unstable();
                list.dedup();
                Some(list)
            }
        };

        let mut options = Self {
            layout: args.layout,
            width: args.width,
            height: args.height,
            fit: args.fit,
            format: args.format,
            quality: args.quality,
            priority: args.priority,
            object_fit: args.object_fit,
            breakpoints,
            operations: args.operations,
            preset: args.preset,
        };
        if options.preset.is_some() {
            // The renderer builds new options once the preset is applied, and those run the checks below.
            return Ok(options);
        }

        if options.width.is_none() && matches!(options.layout, Layout::Fixed | Layout::Constrained)
        {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" layout requires a width.",
                options.layout.value()
            )));
        }
        if options.height.is_none() && options.layout == Layout::FullWidth {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" layout requires a height.",
                options.layout.value()
            )));
        }

        // Both dimensions given signals an intended ratio (already asserted in the generated CSS), so default to cropping to it.
        if options.fit.is_none() && options.width.is_some() && options.height.is_some() {
            options.fit = Some(Fit::Cover);
        }
        Ok(options)
    }

    fn invalid_breakpoint(given: &str) -> Error {
        Error::invalid_argument(format!(
            "The \"breakpoints\" option must only contain positive integers, \"{given}\" given."
        ))
    }
}
