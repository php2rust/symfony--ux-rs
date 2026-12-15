//! `RenderOptionsFactory`: converts the loose, string-typed values coming
//! from Twig (the component's props or the `ux_image()` options array)
//! into a [`RenderOptions`].
//!
//! PHP's coercive-mode `\TypeError` for an option of the wrong type keeps
//! its "must be of type" text, without the "called in" file and line.
//!
//! Upstream: symfony/ux-image src/Twig/RenderOptionsFactory.php

use php_value::{Key, PhpArray, Value};

use crate::exception::{Error, ErrorClass};
use crate::fit::Fit;
use crate::layout::Layout;
use crate::php::{join_keys, key_string, scalar_string};
use crate::renderer::render_options::{RenderOptions, RenderOptionsArgs};

/// The parameters of `create()`, in order.
pub const PARAMETERS: [&str; 11] = [
    "layout",
    "width",
    "height",
    "fit",
    "format",
    "quality",
    "priority",
    "objectFit",
    "breakpoints",
    "operations",
    "preset",
];

const CLASS: &str = "Symfony\\UX\\Image\\Twig\\RenderOptionsFactory";

/// The arguments of `create()`, with PHP's defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct CreateArgs {
    /// `$layout`.
    pub layout: String,
    /// `$width`.
    pub width: Option<i64>,
    /// `$height`.
    pub height: Option<i64>,
    /// `$fit`.
    pub fit: Option<String>,
    /// `$format`.
    pub format: Option<String>,
    /// `$quality`.
    pub quality: Option<i64>,
    /// `$priority`.
    pub priority: bool,
    /// `$objectFit`.
    pub object_fit: Option<String>,
    /// `$breakpoints`.
    pub breakpoints: Option<Vec<Value>>,
    /// `$operations`.
    pub operations: PhpArray,
    /// `$preset`.
    pub preset: Option<String>,
}

impl Default for CreateArgs {
    fn default() -> Self {
        Self {
            layout: "constrained".to_owned(),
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

/// `RenderOptionsFactory::createFromArray($options)`.
///
/// Spreading an unvetted array over `create()` would raise a raw PHP
/// "Unknown named parameter" Error, so `ux_image()`'s options array goes
/// through here first.
pub fn create_from_array(options: &PhpArray) -> Result<RenderOptions, Error> {
    let unknown: Vec<&Key> = options
        .keys()
        .filter(|key| !PARAMETERS.contains(&key_string(key).as_str()))
        .collect();
    if !unknown.is_empty() {
        return Err(Error::invalid_argument(format!(
            "Unknown image option \"{}\": expected one of \"{}\".",
            join_keys(unknown),
            PARAMETERS.join("\", \"")
        )));
    }
    create(args_from_array(options, "create", &PARAMETERS)?)
}

/// `RenderOptionsFactory::create(...)`.
pub fn create(args: CreateArgs) -> Result<RenderOptions, Error> {
    RenderOptions::new(RenderOptionsArgs {
        layout: layout(&args.layout)?,
        width: args.width,
        height: args.height,
        fit: args.fit.as_deref().map(fit).transpose()?,
        format: args.format,
        quality: args.quality,
        priority: args.priority,
        object_fit: args.object_fit,
        breakpoints: args.breakpoints,
        operations: args.operations,
        preset: args.preset,
    })
}

fn layout(layout: &str) -> Result<Layout, Error> {
    Layout::try_from_value(layout).ok_or_else(|| {
        let cases: Vec<&str> = Layout::CASES.iter().map(|case| case.value()).collect();
        Error::invalid_argument(format!(
            "Invalid \"layout\" value \"{layout}\": expected one of \"{}\".",
            cases.join("\", \"")
        ))
    })
}

/// `RenderOptionsFactory::fit($fit)`.
pub fn fit(fit: &str) -> Result<Fit, Error> {
    Fit::try_from_value(fit).ok_or_else(|| {
        let cases: Vec<&str> = Fit::CASES.iter().map(|case| case.value()).collect();
        Error::invalid_argument(format!(
            "Invalid \"fit\" value \"{fit}\": expected one of \"{}\".",
            cases.join("\", \"")
        ))
    })
}

/// The named arguments `options` gives `$class::$method(...)`, coerced as
/// PHP's coercive mode does. `parameters` lists the method's parameters
/// in order, for the argument number of a `\TypeError`.
fn args_from_array(
    options: &PhpArray,
    method: &str,
    parameters: &[&str],
) -> Result<CreateArgs, Error> {
    let mut args = CreateArgs::default();
    let argument = Argument {
        class: CLASS,
        method,
        parameters,
    };
    for (key, value) in options.iter() {
        let name = key_string(key);
        match name.as_str() {
            "layout" => args.layout = argument.string(&name, value)?,
            "width" => args.width = argument.nullable_int(&name, value)?,
            "height" => args.height = argument.nullable_int(&name, value)?,
            "fit" => args.fit = argument.nullable_string(&name, value)?,
            "format" => args.format = argument.nullable_string(&name, value)?,
            "quality" => args.quality = argument.nullable_int(&name, value)?,
            "priority" => args.priority = argument.bool(&name, value)?,
            "objectFit" => args.object_fit = argument.nullable_string(&name, value)?,
            "breakpoints" => {
                args.breakpoints = match value {
                    Value::Null => None,
                    Value::Array(list) => Some(list.iter().map(|(_, v)| v.clone()).collect()),
                    other => return Err(argument.type_error(&name, "?array", other)),
                };
            }
            "operations" => {
                args.operations = match value {
                    Value::Array(map) => map.clone(),
                    other => return Err(argument.type_error(&name, "array", other)),
                };
            }
            "preset" => args.preset = argument.nullable_string(&name, value)?,
            _ => {}
        }
    }
    Ok(args)
}

/// Coerces named arguments of one method as PHP's coercive mode does.
pub(crate) struct Argument<'a> {
    pub(crate) class: &'a str,
    pub(crate) method: &'a str,
    pub(crate) parameters: &'a [&'a str],
}

impl Argument<'_> {
    pub(crate) fn type_error(&self, name: &str, wanted: &str, given: &Value) -> Error {
        let position = self
            .parameters
            .iter()
            .position(|parameter| *parameter == name)
            .map_or(0, |position| position + 1);
        Error::new(
            ErrorClass::Type,
            format!(
                "{}::{}(): Argument #{position} (${name}) must be of type {wanted}, {} given",
                self.class,
                self.method,
                given.debug_type()
            ),
        )
    }

    pub(crate) fn string(&self, name: &str, value: &Value) -> Result<String, Error> {
        match value {
            Value::String(s) => Ok(s.to_string_lossy().into_owned()),
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(scalar_string(value)),
            other => Err(self.type_error(name, "string", other)),
        }
    }

    pub(crate) fn nullable_string(
        &self,
        name: &str,
        value: &Value,
    ) -> Result<Option<String>, Error> {
        match value {
            Value::Null => Ok(None),
            Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
                self.string(name, value).map(Some)
            }
            other => Err(self.type_error(name, "?string", other)),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "PHP accepts a float with no fractional part as an int"
    )]
    pub(crate) fn nullable_int(&self, name: &str, value: &Value) -> Result<Option<i64>, Error> {
        match value {
            Value::Null => Ok(None),
            Value::Int(i) => Ok(Some(*i)),
            Value::Bool(b) => Ok(Some(i64::from(*b))),
            Value::Float(f) if f.fract() == 0.0 && f.is_finite() => Ok(Some(*f as i64)),
            Value::String(s) => s
                .to_string_lossy()
                .trim_start_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C'])
                .trim_end_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C'])
                .parse::<i64>()
                .map(Some)
                .map_err(|_| self.type_error(name, "?int", value)),
            other => Err(self.type_error(name, "?int", other)),
        }
    }

    pub(crate) fn bool(&self, name: &str, value: &Value) -> Result<bool, Error> {
        match value {
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                Ok(value.is_truthy())
            }
            other => Err(self.type_error(name, "bool", other)),
        }
    }
}
