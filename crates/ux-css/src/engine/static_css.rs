//! Port of `Symfony\UX\Css\Engine\StaticCss` (internal): the `css` rules of
//! Panda's `StaticCss` (packages/core/src/static-css.ts).
//!
//! They give the style hashes
//! of values no template writes as is, so that `css()` can give them at
//! runtime.
//!
//! Upstream: symfony/ux-css src/Engine/StaticCss.php

use php_value::{Key, PhpArray, Value};

use crate::engine::engine::Engine;
use crate::engine::js_value;
use crate::exception::Error;
use crate::php;

/// `new StaticCss($engine)` and its `styles()`: `rules` is a list of arrays
/// of `properties`, `conditions` and `responsive`.
pub fn styles(engine: &Engine, rules: &PhpArray) -> Result<Vec<PhpArray>, Error> {
    let breakpoints = php::path_array(engine.config(), ["theme", "breakpoints"]);
    let mut styles = Vec::new();
    for rule in rules.values().filter_map(Value::as_array) {
        let mut conditions = php::texts(php::get(rule, "conditions"))?;
        if php::get(rule, "responsive").is_some_and(Value::is_truthy) {
            for breakpoint in breakpoints.keys() {
                conditions.push(js_value::key_text(breakpoint)?.into_owned());
            }
        }
        for (property, values) in php::get_array(rule, "properties").into_iter().flatten() {
            let empty = PhpArray::new();
            let values = values.as_array().unwrap_or(&empty);
            for value in expand(engine, &js_value::key_text(property)?, values)? {
                let mut style = PhpArray::new();
                style.insert(
                    property.clone(),
                    if conditions.is_empty() {
                        value
                    } else {
                        Value::Array(conditional_value(engine, &conditions, &value))
                    },
                );
                styles.push(style);
            }
        }
    }
    Ok(styles)
}

/// `expand()`.
fn expand(engine: &Engine, property: &str, values: &PhpArray) -> Result<Vec<Value>, Error> {
    let mut expanded = Vec::new();
    for value in values.values() {
        if matches!(value, Value::String(text) if *text == "*") {
            let utilities = engine.utilities()?;
            let keys = utilities.property_keys(utilities.resolve_shorthand(property))?;
            expanded.extend(keys.into_iter().map(Value::from));
        } else {
            expanded.push(value.clone());
        }
    }
    Ok(expanded)
}

/// `conditionalValue()`.
fn conditional_value(engine: &Engine, conditions: &[String], value: &Value) -> PhpArray {
    let configured = php::get_array(engine.config(), "conditions");
    let mut conditional = PhpArray::new();
    conditional.insert("base", value.clone());
    for condition in conditions {
        let is_configured =
            configured.is_some_and(|names| names.contains_key(&Key::from(condition.as_str())));
        let key = if is_configured {
            format!("_{condition}")
        } else {
            condition.clone()
        };
        conditional.insert(key, value.clone());
    }
    conditional
}
