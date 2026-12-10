//! Port of `Symfony\UX\Icons\Icon` (internal): an SVG icon, its inner
//! markup and the attributes of its `<svg>` element.
//!
//! Upstream: symfony/ux-icons src/Icon.php

use std::fmt;
#[expect(
    clippy::disallowed_types,
    reason = "VarExporter's class hooks are shared closures"
)]
use std::sync::Arc;
use std::sync::Once;

use php_value::deep_clone::{DeepCloner, NotInstantiable};
use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_var_exporter::deep_clone::{self, Restored, State};
use twig::runtime::escaper::html;

use crate::exception::Error;

/// The PHP class name.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Icon";

/// `Icon`.
#[derive(Debug, Clone, PartialEq)]
pub struct Icon {
    inner_svg: String,
    /// `array<string, string|bool|int|float>`.
    attributes: PhpArray,
}

/// `$` of a PCRE pattern without `D`: the end, or before a final `\n`.
fn without_final_newline(s: &str) -> &str {
    s.strip_suffix('\n').unwrap_or(s)
}

/// `[a-z0-9]+(-[a-z0-9]+)*`.
fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// `ctype_alnum($text)`: a non-empty string of ASCII letters and digits.
fn ctype_alnum(text: &[u8]) -> bool {
    !text.is_empty() && text.iter().all(u8::is_ascii_alphanumeric)
}

impl Icon {
    /// `Icon::idToName($id)`: transforms a valid icon ID into an icon
    /// name.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` if the ID is not valid.
    pub fn id_to_name(id: &str) -> Result<String, Error> {
        if !Self::is_valid_id(id) {
            return Err(Error::InvalidArgument(format!(
                "The id \"{id}\" is not a valid id."
            )));
        }

        Ok(id.replace("--", ":"))
    }

    /// `Icon::nameToId($name)`: transforms a valid icon name into an ID.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` if the name is not valid.
    pub fn name_to_id(name: &str) -> Result<String, Error> {
        if !Self::is_valid_name(name) {
            return Err(Error::InvalidArgument(format!(
                "The name \"{name}\" is not a valid name."
            )));
        }

        Ok(name.replace(':', "--"))
    }

    /// `Icon::isValidId($id)`: slugs of lowercase letters, numbers and
    /// hyphens, separated by double hyphens
    /// (`#^([a-z0-9]+(-[a-z0-9]+)*)(--[a-z0-9]+(-[a-z0-9]+)*)*$#`).
    #[must_use]
    pub fn is_valid_id(id: &str) -> bool {
        without_final_newline(id).split("--").all(is_slug)
    }

    /// `Icon::isValidName($name)`: slugs of lowercase letters, numbers and
    /// hyphens, separated by colons
    /// (`#^([a-z0-9]+(-[a-z0-9]+)*)(:[a-z0-9]+(-[a-z0-9]+)*)*$#`).
    #[must_use]
    pub fn is_valid_name(name: &str) -> bool {
        without_final_newline(name).split(':').all(is_slug)
    }

    /// `new Icon($innerSvg, $attributes)`.
    pub fn new(inner_svg: impl Into<String>, attributes: PhpArray) -> Self {
        Self {
            inner_svg: inner_svg.into(),
            attributes,
        }
    }

    /// `toHtml()`.
    #[must_use]
    pub fn to_html(&self) -> String {
        let mut html_attributes = Vec::new();
        for (name, value) in self.attributes.iter() {
            let name = name.bytes();
            if matches!(value, Value::Bool(false)) {
                continue;
            }

            // Special case for aria-* attributes
            // https://www.w3.org/TR/wai-aria-1.1/#state_prop_def
            let value = if matches!(value, Value::Bool(true)) && name.starts_with(b"aria-") {
                Value::from("true")
            } else {
                value.clone()
            };

            html_attributes.push(b' ');
            html_attributes.extend_from_slice(&name);
            if matches!(value, Value::Bool(true)) {
                continue;
            }

            let text = value.to_php_string().unwrap_or_default();
            html_attributes.extend_from_slice(b"=\"");
            html_attributes.extend_from_slice(&html(text.as_bytes()));
            html_attributes.push(b'"');
        }

        format!(
            "<svg{}>{}</svg>",
            String::from_utf8_lossy(&html_attributes),
            self.inner_svg
        )
    }

    /// `getInnerSvg()`.
    #[must_use]
    pub fn inner_svg(&self) -> &str {
        &self.inner_svg
    }

    /// `getAttributes()`.
    #[must_use]
    pub const fn attributes(&self) -> &PhpArray {
        &self.attributes
    }

    /// `withAttributes($attributes)`: a new icon with these attributes
    /// over the current ones.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a name that is not a string or not
    /// valid, and for a value that is not a bool, string, int or float.
    pub fn with_attributes(&self, attributes: &PhpArray) -> Result<Self, Error> {
        for (name, value) in attributes.iter() {
            let Key::Str(name) = name else {
                return Err(Error::InvalidArgument(
                    "Attribute names must be string, \"int\" given.".to_owned(),
                ));
            };
            let name = name.as_bytes();

            if !ctype_alnum(name) && !name.contains(&b'-') {
                return Err(Error::InvalidArgument(format!(
                    "Invalid attribute name \"{}\".",
                    String::from_utf8_lossy(name)
                )));
            }

            if !matches!(
                value,
                Value::String(_) | Value::Bool(_) | Value::Int(_) | Value::Float(_)
            ) {
                return Err(Error::InvalidArgument(format!(
                    "Invalid value type for attribute \"{}\". Boolean, string, int or float allowed, \"{}\" provided. ",
                    String::from_utf8_lossy(name),
                    value.debug_type()
                )));
            }
        }

        // [...$this->attributes, ...$attributes]: the keys are strings
        let mut merged = self.attributes.clone();
        for (name, value) in attributes.iter() {
            merged.insert(name.clone(), value.clone());
        }

        Ok(Self::new(self.inner_svg.clone(), merged))
    }
}

impl fmt::Display for Icon {
    /// `__toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_html())
    }
}

/// `__serialize()` and `__unserialize()`: how `VarExporter` (a
/// `PhpFilesAdapter`'s files) exports an icon and builds it back,
/// `[$innerSvg, $attributes]`. Called once; later calls do nothing.
#[expect(
    clippy::disallowed_types,
    reason = "VarExporter's class hooks are shared closures"
)]
pub fn register_serialization() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        deep_clone::register_class(
            CLASS,
            Arc::new(|object: &Object| {
                let icon = object.downcast_ref::<Icon>()?;
                Some(State::Unserialize(PhpArray::list([
                    Value::from(icon.inner_svg.as_str()),
                    Value::Array(icon.attributes.clone()),
                ])))
            }),
            Arc::new(|restored| {
                let Restored::Unserialize(data) = restored else {
                    return Err(symfony_var_exporter::Error(format!(
                        "{CLASS} has no properties to restore."
                    )));
                };
                let inner_svg = data
                    .get(&Key::Int(0))
                    .and_then(Value::to_php_string)
                    .map_or_default(|s| s.to_string_lossy().into_owned());
                let attributes = match data.get(&Key::Int(1)) {
                    Some(Value::Array(attributes)) => attributes.clone(),
                    _ => PhpArray::new(),
                };
                Ok(new_object(Icon {
                    inner_svg,
                    attributes,
                }))
            }),
        );
    });
}

/// An icon is a PHP object too, so that a cache pool can store it (a
/// `CacheIconRegistry` value) and copy it as `serialize()` does.
impl PhpObject for Icon {
    fn class(&self) -> &str {
        CLASS
    }

    /// No public properties.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `__toString()`.
    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.to_html()))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        "Stringable".eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }

    /// The icon is immutable: a copy is the same icon.
    fn deep_clone(&self, _: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(new_object(self.clone()))
    }

    fn methods(&self) -> Vec<String> {
        [
            "toHtml",
            "getInnerSvg",
            "getAttributes",
            "withAttributes",
            "__toString",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "tohtml" | "__tostring" => Value::from(self.to_html()),
            "getinnersvg" => Value::from(self.inner_svg.as_str()),
            "getattributes" => Value::Array(self.attributes.clone()),
            "withattributes" => {
                let attributes = match arguments.first() {
                    Some(Value::Array(attributes)) => attributes,
                    other => {
                        return Some(Err(Thrown::new(
                            "TypeError",
                            format!(
                                "{CLASS}::withAttributes(): Argument #1 ($attributes) must be of type array, {} given",
                                other.map_or_else(|| "null".to_owned(), Value::debug_type)
                            ),
                            0,
                        )));
                    }
                };
                match self.with_attributes(attributes) {
                    Ok(icon) => Value::new_object(icon),
                    Err(e) => return Some(Err(Thrown::new(e.class(), e.message(), 0))),
                }
            }
            _ => return None,
        }))
    }
}
