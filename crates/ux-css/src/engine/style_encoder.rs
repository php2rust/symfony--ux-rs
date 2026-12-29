//! Port of `Symfony\UX\Css\Engine\StyleEncoder` (internal): Panda's
//! `StyleEncoder::hashStyleObject()` (packages/core/src/style-encoder.ts).
//!
//! Upstream: symfony/ux-css src/Engine/StyleEncoder.php

use indexmap::IndexSet;
use php_value::{PhpArray, Value};

use crate::engine::conditions::Conditions;
use crate::engine::js_value;
use crate::engine::style_entry::StyleEntry;
use crate::engine::utilities::Utilities;
use crate::exception::Error;

/// `StyleEncoder`.
#[derive(Debug, Clone, Copy)]
pub struct StyleEncoder<'a> {
    utilities: &'a Utilities,
    conditions: &'a Conditions,
}

/// The state of `traverse()`.
#[derive(Default)]
struct Traversal {
    entries: IndexSet<StyleEntry>,
    path: Vec<String>,
    previous_property: String,
}

impl<'a> StyleEncoder<'a> {
    /// `new StyleEncoder($utilities, $conditions)`.
    #[must_use]
    pub const fn new(utilities: &'a Utilities, conditions: &'a Conditions) -> Self {
        Self {
            utilities,
            conditions,
        }
    }

    /// `encode()`; an error when a value is neither a scalar nor a style
    /// object.
    pub fn encode(&self, styles: &PhpArray) -> Result<Vec<StyleEntry>, Error> {
        let mut traversal = Traversal::default();
        self.traverse(&self.normalize(styles)?, &mut traversal)?;
        Ok(traversal.entries.into_iter().collect())
    }

    /// `traverse()`.
    fn traverse(&self, styles: &PhpArray, traversal: &mut Traversal) -> Result<(), Error> {
        for (key, value) in styles {
            if let Value::String(text) = value
                && (text.as_bytes().starts_with(b"http://")
                    || text.as_bytes().starts_with(b"https://"))
            {
                continue;
            }
            let key = js_value::key_text(key)?.into_owned();
            let is_condition = self.conditions.is_condition(&key);
            traversal.path.push(key.clone());
            if let Value::Array(value) = value {
                if !is_condition {
                    traversal.previous_property = key;
                }
                self.traverse(value, traversal)?;
            } else {
                let property = if is_condition {
                    traversal.previous_property.clone()
                } else {
                    key
                };
                assert_scalar(value, &traversal.path)?;
                traversal.entries.insert(StyleEntry {
                    property: property.clone(),
                    value: js_value::to_string(value)?,
                    conditions: self.resolve_conditions(&traversal.path),
                });
                traversal.previous_property = property;
            }
            traversal.path.pop();
        }
        Ok(())
    }

    /// `resolveConditions()`.
    fn resolve_conditions(&self, path: &[String]) -> Vec<String> {
        path.iter()
            .filter(|part| *part != "base" && self.conditions.is_condition(part))
            .cloned()
            .collect()
    }

    /// `normalize()`.
    fn normalize(&self, styles: &PhpArray) -> Result<PhpArray, Error> {
        normalize(styles, &self.conditions.breakpoints.keys, &|key| {
            self.utilities.resolve_shorthand(key).to_owned()
        })
    }
}

/// The exception for a value that is neither a scalar nor a style object.
pub(crate) fn assert_scalar(value: &Value, path: &[String]) -> Result<(), Error> {
    if value.is_scalar() {
        return Ok(());
    }
    Err(Error::UnsupportedStyle(format!(
        "The value of \"{}\" must be a string, a number or a boolean, \"{}\" given.",
        path.join("."),
        value.debug_type()
    )))
}

/// `normalize()` and `toResponsive()`, which `ClassNameGenerator` has too:
/// each shorthand as its property, each list as an object by breakpoint,
/// and no null.
pub(crate) fn normalize(
    styles: &PhpArray,
    breakpoint_keys: &[String],
    resolve_shorthand: &impl Fn(&str) -> String,
) -> Result<PhpArray, Error> {
    let mut normalized = PhpArray::new();
    for (key, value) in styles {
        let key = js_value::key_text(key)?;
        let value = match value {
            Value::Null => continue,
            Value::Array(list) if list.is_list() => {
                Value::Array(to_responsive(list, breakpoint_keys))
            }
            Value::Array(nested) => {
                Value::Array(normalize(nested, breakpoint_keys, resolve_shorthand)?)
            }
            value => value.clone(),
        };
        normalized.insert(resolve_shorthand(&key), value);
    }
    Ok(normalized)
}

/// `toResponsive()`.
fn to_responsive(values: &PhpArray, breakpoint_keys: &[String]) -> PhpArray {
    let mut responsive = PhpArray::new();
    for (index, value) in values.values().enumerate() {
        if !value.is_null() {
            let key = breakpoint_keys.get(index).map_or("undefined", |key| key);
            responsive.insert(key, value.clone());
        }
    }
    responsive
}
