//! Port of `Symfony\UX\Icons\Twig\UXIconRuntime` (internal): renders the
//! `ux_icon` function, with html-extra's attribute values, and drops a
//! missing icon when the bundle ignores them.
//!
//! Upstream: symfony/ux-icons src/Twig/UXIconRuntime.php

use std::fmt;

use php_value::{Key, PhpArray, PhpString, Value};
use psr_log::LoggerInterface;
use twig::Error;
use twig::runtime::{Call, R, to_php_string};
use twig_html_extra::runtime::html_attr_value;

use crate::exception;
use crate::icon_renderer_interface::IconRendererInterface;

/// The runtime's class.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Twig\\UXIconRuntime";

/// What to do with an icon that no registry has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotFound {
    /// Throw `IconNotFoundException` (`ignore_not_found: false`).
    #[default]
    Throw,
    /// Log a warning and render nothing (`ignore_not_found: true`).
    Ignore,
}

/// `UXIconRuntime`.
pub struct UXIconRuntime {
    icon_renderer: Box<dyn IconRendererInterface>,
    not_found: NotFound,
    logger: Option<Box<dyn LoggerInterface>>,
}

impl fmt::Debug for UXIconRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UXIconRuntime")
            .field("not_found", &self.not_found)
            .finish_non_exhaustive()
    }
}

/// A PHP exception of the package as a Twig error of the same class.
fn twig_error(e: &exception::Error) -> Error {
    Error::exception(e.class(), e.message())
}

impl UXIconRuntime {
    /// `new UXIconRuntime($iconRenderer, $ignoreNotFound, $logger)`.
    #[must_use]
    pub fn new(
        icon_renderer: Box<dyn IconRendererInterface>,
        not_found: NotFound,
        logger: Option<Box<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            icon_renderer,
            not_found,
            logger,
        }
    }

    /// `renderIcon($name, $attributes)`.
    ///
    /// # Errors
    ///
    /// html-extra's `RuntimeError` for an attribute value it cannot
    /// write, and `IconNotFoundException` (unless ignored) and the
    /// renderer's other exceptions, as Twig errors of their class.
    pub fn render_icon(&self, name: &str, attributes: &PhpArray) -> Result<String, Error> {
        let mut resolved = PhpArray::new();
        for (key, value) in attributes.iter() {
            // htmlAttrValue() returns a string unchanged
            if matches!(value, Value::String(_)) {
                resolved.insert(key.clone(), value.clone());
                continue;
            }

            // "false" marks an omitted attribute, so it also drops the renderer defaults.
            let value = html_attr_value(&key.bytes(), value)?
                .map_or(Value::Bool(false), |v| Value::String(PhpString::from(v)));
            resolved.insert(key.clone(), value);
        }

        match self.icon_renderer.render_icon(name, &resolved) {
            Ok(svg) => Ok(svg),
            Err(exception::Error::IconNotFound(e)) if self.not_found == NotFound::Ignore => {
                if let Some(logger) = &self.logger {
                    logger.warning(e.message(), Vec::new());
                }

                Ok(String::new())
            }
            Err(e) => Err(twig_error(&e)),
        }
    }

    /// `render($args)`: the `name` argument and the attributes (the
    /// `UX:Icon` Twig component).
    ///
    /// # Errors
    ///
    /// As [`Self::render_icon`], and PHP's errors for a missing or
    /// non-string `name`.
    pub fn render(&self, args: &PhpArray) -> Result<String, Error> {
        let name_key = Key::from("name");
        let name = match args.get(&name_key) {
            None => {
                return Err(Error::exception(
                    "ErrorException",
                    "Undefined array key \"name\"",
                ));
            }
            Some(name) => name_string(name)?,
        };
        let mut attributes = args.clone();
        attributes.remove(&name_key);

        self.render_icon(&name, &attributes)
    }
}

/// The `string $name` parameter in PHP's coercive typing mode.
fn name_string(value: &Value) -> Result<String, Error> {
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            Ok(String::from_utf8_lossy(to_php_string(value)?.as_bytes()).into_owned())
        }
        Value::Object(o) if o.is_stringable() => {
            Ok(String::from_utf8_lossy(to_php_string(value)?.as_bytes()).into_owned())
        }
        other => Err(Error::exception(
            "TypeError",
            format!(
                "{CLASS}::renderIcon(): Argument #1 ($name) must be of type string, {} given",
                other.debug_type()
            ),
        )),
    }
}

/// The `ux_icon` function: `getRuntime(UXIconRuntime::class)->renderIcon()`.
pub fn ux_icon_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let name = name_string(&arguments.next().unwrap_or_default())?;
    let attributes = match arguments.next() {
        None => PhpArray::new(),
        Some(Value::Array(array)) => array,
        Some(other) => {
            return Err(Error::exception(
                "TypeError",
                format!(
                    "{CLASS}::renderIcon(): Argument #2 ($attributes) must be of type array, {} given",
                    other.debug_type()
                ),
            ));
        }
    };
    let runtime = call.env.runtime_of::<UXIconRuntime>(CLASS)?;
    Ok(Value::String(PhpString::from(
        runtime.render_icon(&name, &attributes)?,
    )))
}
