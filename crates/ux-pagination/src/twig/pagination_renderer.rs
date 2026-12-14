//! Port of src/Twig/PaginationRenderer.php: renders a pagination result
//! with a Twig theme.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Twig/PaginationRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "the renderer shares the Twig environment (Rc), as PHP shares the object"
)]

use std::rc::Rc;
use std::{fmt, str};

use php_value::{Key, PhpArray, Value};
use twig::Environment;
use twig::runtime::call_arrow;

use crate::php_object::pagination_of;
use crate::{Error, PaginationInterface, Result};

/// The default theme.
pub const DEFAULT_THEME: &str = "@UXPagination/theme/default.html.twig";

/// The optional arguments of `renderPagination()`.
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// `$attributes` (`[]`).
    pub attributes: PhpArray,
    /// `$theme` (`null`: the default theme).
    pub theme: Option<String>,
    /// `$showInfo` (`true`).
    pub show_info: bool,
    /// `$navigationAttributes` (`[]`).
    pub navigation_attributes: PhpArray,
    /// `$linkAttributes`: an array, or a `\Closure` value that takes the
    /// link context (`[]`).
    pub link_attributes: Value,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            attributes: PhpArray::new(),
            theme: None,
            show_info: true,
            navigation_attributes: PhpArray::new(),
            link_attributes: Value::Array(PhpArray::new()),
        }
    }
}

/// `final class PaginationRenderer`.
#[derive(Clone)]
pub struct PaginationRenderer {
    twig: Rc<Environment>,
    default_theme: String,
}

impl fmt::Debug for PaginationRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaginationRenderer")
            .field("default_theme", &self.default_theme)
            .finish_non_exhaustive()
    }
}

impl PaginationRenderer {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\Twig\\PaginationRenderer";

    /// `new PaginationRenderer($twig, $defaultTheme)`; `None` is
    /// `'@UXPagination/theme/default.html.twig'`.
    #[must_use]
    pub fn new(twig: Rc<Environment>, default_theme: Option<&str>) -> Self {
        Self {
            twig,
            default_theme: default_theme.unwrap_or(DEFAULT_THEME).to_owned(),
        }
    }

    /// The default theme.
    #[must_use]
    pub fn default_theme(&self) -> &str {
        &self.default_theme
    }

    /// `renderPagination($pagination, ...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an invalid argument, or what the
    /// theme throws.
    pub fn render_pagination(&self, pagination: &Value, options: &RenderOptions) -> Result<String> {
        self.render_in(&self.twig, pagination, options)
    }

    /// [`Self::render_pagination`] with `twig`: a template that calls
    /// `ux_pagination()` renders the theme with its own environment.
    ///
    /// # Errors
    ///
    /// As [`Self::render_pagination`].
    pub fn render_in(
        &self,
        twig: &Environment,
        pagination: &Value,
        options: &RenderOptions,
    ) -> Result<String> {
        let result = pagination_of(pagination).ok_or_else(|| Error::Thrown {
            class: "TypeError".to_owned(),
            message: format!(
                "{}::renderPagination(): Argument #1 ($pagination) must be of type Symfony\\UX\\Pagination\\PaginationInterface, {} given",
                Self::CLASS,
                pagination.debug_type()
            ),
        })?;
        let theme = options.theme.as_deref().unwrap_or(&self.default_theme);
        if php_trim(theme).is_empty() {
            return Err(Error::invalid_argument(
                "The \"theme\" argument must be a non-empty string or null.",
            ));
        }

        let mut context = PhpArray::new();
        context.insert("pagination", pagination.clone());
        context.insert(
            "attributes",
            Value::Array(normalize_attributes(
                &options.attributes,
                "attributes",
                false,
            )?),
        );
        context.insert(
            "navigation_attributes",
            Value::Array(normalize_attributes(
                &options.navigation_attributes,
                "navigationAttributes",
                false,
            )?),
        );
        context.insert("show_info", Value::Bool(options.show_info));
        context.insert("numbered", Value::Bool(result.as_numbered().is_some()));
        context.insert(
            "link_attributes",
            Value::Array(resolve_link_attributes(
                twig,
                result,
                &options.link_attributes,
            )?),
        );

        let html = twig
            .render(theme.as_bytes(), context)
            .map_err(|e| twig_error(&e))?;
        Ok(String::from_utf8_lossy(&html).into_owned())
    }
}

/// A Twig error as a thrown exception.
pub(crate) fn twig_error(error: &twig::Error) -> Error {
    Error::Thrown {
        class: error.class().to_owned(),
        message: String::from_utf8_lossy(error.message()).into_owned(),
    }
}

/// `trim($value)`.
fn php_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// The link attributes: an array, or what the closure gives for a link.
enum LinkAttributes<'a> {
    Array(&'a PhpArray),
    Closure(&'a Value),
}

/// `resolveLinkAttributes($pagination, $attributes)`.
fn resolve_link_attributes(
    twig: &Environment,
    pagination: &dyn PaginationInterface,
    attributes: &Value,
) -> Result<PhpArray> {
    let attributes = match attributes {
        Value::Array(array) => LinkAttributes::Array(array),
        Value::Object(object) if object.class() == "Closure" => LinkAttributes::Closure(attributes),
        other => {
            return Err(Error::Thrown {
                class: "TypeError".to_owned(),
                message: format!(
                    "{}::renderPagination(): Argument #6 ($linkAttributes) must be of type Closure|array, {} given",
                    PaginationRenderer::CLASS,
                    other.debug_type()
                ),
            });
        }
    };
    let mut links = PhpArray::new();
    if matches!(attributes, LinkAttributes::Array(array) if array.is_empty()) {
        links.insert("previous", Value::Array(PhpArray::new()));
        links.insert("pages", Value::Array(PhpArray::new()));
        links.insert("next", Value::Array(PhpArray::new()));
        return Ok(links);
    }

    let resolve = |context: PhpArray| -> Result<Value> {
        let resolved = match &attributes {
            LinkAttributes::Array(array) => Value::Array((*array).clone()),
            LinkAttributes::Closure(closure) => {
                call_arrow(twig, closure, &[Value::Array(context)]).map_err(|e| twig_error(&e))?
            }
        };
        let Value::Array(resolved) = resolved else {
            return Err(Error::invalid_argument(
                "The \"linkAttributes\" callable must return an array.",
            ));
        };
        Ok(Value::Array(normalize_attributes(
            &resolved,
            "linkAttributes",
            true,
        )?))
    };

    let previous = if pagination.has_previous()? {
        resolve(create_link_context(pagination, Relation::Previous)?)?
    } else {
        Value::Array(PhpArray::new())
    };

    let mut pages = PhpArray::new();
    if let Some(numbered) = pagination.as_numbered() {
        for link in numbered.get_pages()?.links()? {
            if !link.is_gap && !link.is_current {
                let mut context = PhpArray::new();
                context.insert("relation", Value::from("page"));
                context.insert("url", Value::from(link.url.as_str()));
                context.insert("page", Value::Int(link.page));
                context.insert("cursor", Value::Null);
                pages.insert(Key::Int(link.page), resolve(context)?);
            }
        }
    }

    let next = if pagination.has_next()? {
        resolve(create_link_context(pagination, Relation::Next)?)?
    } else {
        Value::Array(PhpArray::new())
    };

    links.insert("previous", previous);
    links.insert("pages", Value::Array(pages));
    links.insert("next", next);
    Ok(links)
}

/// `'previous'|'next'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relation {
    Previous,
    Next,
}

impl Relation {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Previous => "previous",
            Self::Next => "next",
        }
    }
}

/// `createLinkContext($pagination, $relation)`.
fn create_link_context(
    pagination: &dyn PaginationInterface,
    relation: Relation,
) -> Result<PhpArray> {
    let previous = relation == Relation::Previous;
    let page = pagination
        .as_numbered()
        .map(|numbered| numbered.get_current_page() + if previous { -1 } else { 1 });
    let cursor = match pagination.as_cursor() {
        Some(cursor) if previous => cursor.get_previous_cursor()?,
        Some(cursor) => cursor.get_next_cursor()?,
        None => None,
    };
    let url = if previous {
        pagination.get_previous_url()?
    } else {
        pagination.get_next_url()?
    };
    let Some(url) = url else {
        return Err(Error::invalid_argument(format!(
            "Pagination reports a \"{}\" link without a URL.",
            relation.as_str()
        )));
    };
    let mut context = PhpArray::new();
    context.insert("relation", Value::from(relation.as_str()));
    context.insert("url", Value::from(url.as_str()));
    context.insert("page", page.map_or(Value::Null, Value::Int));
    context.insert(
        "cursor",
        cursor.map_or(Value::Null, |cursor| Value::from(cursor.as_str())),
    );
    Ok(context)
}

/// `preg_match('/^[^\s"\'<>\/=]+$/uD', $name)`: PCRE's `\s` without
/// `UCP` is ASCII white space.
fn is_valid_attribute_name(name: &[u8]) -> bool {
    !name.is_empty()
        && str::from_utf8(name).is_ok()
        && !name.iter().any(|byte| {
            matches!(
                byte,
                b' ' | b'\t'
                    | b'\n'
                    | b'\x0B'
                    | b'\x0C'
                    | b'\r'
                    | b'"'
                    | b'\''
                    | b'<'
                    | b'>'
                    | b'/'
                    | b'='
            )
        })
}

/// `normalizeAttributes($attributes, $argument, $forbidHref)`.
fn normalize_attributes(
    attributes: &PhpArray,
    argument: &str,
    forbid_href: bool,
) -> Result<PhpArray> {
    let mut normalized = PhpArray::new();
    for (name, value) in attributes.iter() {
        let Key::Str(name) = name else {
            return Err(Error::invalid_argument(format!(
                "Invalid attribute name in \"{argument}\"."
            )));
        };
        if !is_valid_attribute_name(name.as_bytes()) {
            return Err(Error::invalid_argument(format!(
                "Invalid attribute name in \"{argument}\"."
            )));
        }
        let lower = name.as_bytes().to_ascii_lowercase();
        if forbid_href && lower == b"href" {
            return Err(Error::invalid_argument(
                "The \"linkAttributes\" option cannot override the \"href\" attribute.",
            ));
        }
        let is_class = lower == b"class";
        let stringable = matches!(value, Value::Object(object) if object.is_stringable());
        if is_class && !matches!(value, Value::Null | Value::String(_)) && !stringable {
            return Err(Error::invalid_argument(format!(
                "Invalid \"class\" value in \"{argument}\"; expected string or null."
            )));
        }
        let scalar = matches!(
            value,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
        );
        if !matches!(value, Value::Null) && !scalar && !stringable {
            return Err(Error::invalid_argument(format!(
                "Attribute \"{}\" in \"{argument}\" is not scalar or Stringable.",
                name.to_string_lossy()
            )));
        }
        let value = match value {
            Value::Object(object) => object.to_php_string().map_or(Value::Null, Value::String),
            other => other.clone(),
        };
        let key = if is_class {
            Key::from("class")
        } else {
            Key::Str(name.clone())
        };
        normalized.insert(key, value);
    }
    Ok(normalized)
}
