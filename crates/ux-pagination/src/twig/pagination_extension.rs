//! Port of src/Twig/PaginationExtension.php: the `ux_pagination` Twig
//! function and the `ux:pagination` component entry point.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Twig/PaginationExtension.php

use std::any::Any;

use php_value::{Key, PhpArray, Value};
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{Error as TwigError, TwigCallable, named_functions};

use crate::php_object::pagination_of;
use crate::twig::callables;
use crate::twig::pagination_renderer::{PaginationRenderer, RenderOptions};
use crate::{Error, Result};

/// `final class PaginationExtension`.
#[derive(Debug, Clone)]
pub struct PaginationExtension {
    renderer: PaginationRenderer,
}

impl PaginationExtension {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Twig\\PaginationExtension";

    /// `new PaginationExtension($renderer)`.
    #[must_use]
    pub const fn new(renderer: PaginationRenderer) -> Self {
        Self { renderer }
    }

    /// The renderer.
    #[must_use]
    pub const fn renderer(&self) -> &PaginationRenderer {
        &self.renderer
    }

    /// `renderPagination($pagination, ...)`: `{{ ux_pagination(posts) }}`.
    ///
    /// # Errors
    ///
    /// The renderer's.
    pub fn render_pagination(&self, pagination: &Value, options: &RenderOptions) -> Result<String> {
        self.renderer.render_pagination(pagination, options)
    }

    /// `render($args)`: called by the `ux:pagination` component.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an invalid argument, or the
    /// renderer's.
    pub fn render(&self, args: &PhpArray) -> Result<String> {
        let (pagination, options) = Self::render_arguments(args)?;
        self.render_pagination(&pagination, &options)
    }

    /// The arguments of `render($args)`.
    fn render_arguments(args: &PhpArray) -> Result<(Value, RenderOptions)> {
        let mut args = args.clone();
        let pagination = args.remove(&Key::from("pagination")).unwrap_or(Value::Null);
        if pagination_of(&pagination).is_none() {
            return Err(Error::invalid_argument(
                "The \"pagination\" argument must be a PaginationInterface instance.",
            ));
        }
        let mut take = |name: &str| match args.remove(&Key::from(name)) {
            Some(Value::Null) | None => None,
            Some(value) => Some(value),
        };
        let attributes = take("attributes").unwrap_or_else(|| Value::Array(PhpArray::new()));
        let theme = take("theme");
        let show_info = take("showInfo").unwrap_or(Value::Bool(true));
        let navigation_attributes =
            take("navigationAttributes").unwrap_or_else(|| Value::Array(PhpArray::new()));
        let link_attributes =
            take("linkAttributes").unwrap_or_else(|| Value::Array(PhpArray::new()));

        let Value::Array(mut attributes) = attributes else {
            return Err(Error::invalid_argument(
                "The \"attributes\" argument must be an array.",
            ));
        };
        let theme = match theme {
            None => None,
            Some(Value::String(theme)) => Some(theme.to_string_lossy().into_owned()),
            Some(_) => {
                return Err(Error::invalid_argument(
                    "The \"theme\" argument must be a string or null.",
                ));
            }
        };
        let Value::Bool(show_info) = show_info else {
            return Err(Error::invalid_argument(
                "The \"showInfo\" argument must be a boolean.",
            ));
        };
        let Value::Array(navigation_attributes) = navigation_attributes else {
            return Err(Error::invalid_argument(
                "The \"navigationAttributes\" argument must be an array.",
            ));
        };
        if !matches!(&link_attributes, Value::Array(_))
            && !matches!(&link_attributes, Value::Object(object) if object.class() == "Closure")
        {
            return Err(Error::invalid_argument(
                "The \"linkAttributes\" argument must be an array or Closure.",
            ));
        }

        // array_replace($attributes, $args)
        for (key, value) in args.iter() {
            attributes.insert(key.clone(), value.clone());
        }
        Ok((
            pagination,
            RenderOptions {
                attributes,
                theme,
                show_info,
                navigation_attributes,
                link_attributes,
            },
        ))
    }
}

/// `PaginationExtension`, as the Twig environment sees it: the
/// `ux_pagination` function.
#[derive(Debug, Clone, Copy, Default)]
pub struct PaginationTwigExtension;

impl Extension for PaginationTwigExtension {
    fn name(&self) -> &'static str {
        PaginationExtension::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_ux_pagination::twig::pagination_extension",
            crate::twig::pagination_extension,
            [ux_pagination_function]
        )
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// A `TypeError` of an argument of `renderPagination()`.
fn type_error(position: usize, name: &str, expected: &str, value: &Value) -> TwigError {
    TwigError::exception(
        "TypeError",
        format!(
            "{}::renderPagination(): Argument #{position} (${name}) must be of type {expected}, {} given",
            PaginationExtension::CLASS,
            value.debug_type()
        ),
    )
}

/// The `ux_pagination` function:
/// `getRuntime(PaginationExtension::class)->renderPagination(...)`, with
/// the calling template's environment.
pub fn ux_pagination_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let mut next = || arguments.next().unwrap_or(Value::Null);
    let pagination = next();
    let attributes = match next() {
        Value::Array(attributes) => attributes,
        other => return Err(type_error(2, "attributes", "array", &other)),
    };
    let theme = match next() {
        Value::Null => None,
        Value::String(theme) => Some(theme.to_string_lossy().into_owned()),
        other => return Err(type_error(3, "theme", "?string", &other)),
    };
    let show_info = match next() {
        Value::Bool(show_info) => show_info,
        other => other.is_truthy(),
    };
    let navigation_attributes = match next() {
        Value::Array(attributes) => attributes,
        other => return Err(type_error(5, "navigationAttributes", "array", &other)),
    };
    let link_attributes = next();
    let runtime = call
        .env
        .runtime_of::<PaginationExtension>(PaginationExtension::CLASS)?;
    let options = RenderOptions {
        attributes,
        theme,
        show_info,
        navigation_attributes,
        link_attributes,
    };
    runtime
        .renderer()
        .render_in(call.env, &pagination, &options)
        .map(|html| Value::from(html.as_str()))
        .map_err(|e| TwigError::exception(e.class(), e.message()))
}
