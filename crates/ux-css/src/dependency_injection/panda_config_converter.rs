//! Port of `Symfony\UX\Css\DependencyInjection\PandaConfigConverter`
//! (internal).
//!
//! It turns the `ux_css` config into the project part of a Panda config, and
//! rejects what Panda would silently accept.
//!
//! Upstream: symfony/ux-css src/DependencyInjection/PandaConfigConverter.php

use std::collections::HashSet;
use std::slice;

use indexmap::IndexMap;
use php_value::{Key, PhpArray, Value, php_array};

use crate::engine::js_value::{key_text, text};
use crate::engine::panda_config;
use crate::engine::tokens::is_composite;
use crate::exception::Error;
use crate::validation::suggestion::did_you_mean;
use crate::{php, preg};

/// `CATEGORIES`.
pub const CATEGORIES: [&str; 23] = [
    "colors",
    "spacing",
    "sizes",
    "radii",
    "fontSizes",
    "fontWeights",
    "lineHeights",
    "fonts",
    "shadows",
    "zIndex",
    "durations",
    "easings",
    "gradients",
    "letterSpacings",
    "borders",
    "borderWidths",
    "blurs",
    "animations",
    "opacity",
    "aspectRatios",
    "cursor",
    "assets",
    "containerNames",
];

/// `LIST_CATEGORIES`.
const LIST_CATEGORIES: [&str; 3] = ["fonts", "easings", "shadows"];

/// `OBJECT_CATEGORIES`.
fn object_example(category: &str) -> Option<&'static str> {
    Some(match category {
        "shadows" => r##"{ offsetX: 0, offsetY: 4, blur: 8, spread: 0, color: "#0003" }"##,
        "gradients" => r#"{ type: "linear", placement: "to right", stops: ["red", "blue"] }"#,
        "borders" => r##"{ width: 1, style: "solid", color: "#ccc" }"##,
        "assets" => r#"{ type: "url", value: "/logo.svg" }"#,
        _ => return None,
    })
}

/// `isToken()`.
fn is_token(token: &PhpArray) -> bool {
    token.is_list() || token.contains_key(&Key::from("value"))
}

/// `mergeTokens()`: puts the tokens of the project on top of default ones; a
/// project token, in any form, replaces the default token or group at the
/// same path.
#[must_use]
pub fn merge_tokens(mut defaults: PhpArray, project: &PhpArray) -> PhpArray {
    for (key, value) in project {
        let merged = match (defaults.get(key), value) {
            (Some(Value::Array(default)), Value::Array(value))
                if !is_token(default) && !is_token(value) =>
            {
                merge_tokens(default.clone(), value).into()
            }
            _ => value.clone(),
        };
        defaults.insert(key.clone(), merged);
    }
    defaults
}

/// The section `name` of the config, which `configure()` makes an array.
fn section<'a>(config: &'a PhpArray, name: &str, empty: &'a PhpArray) -> &'a PhpArray {
    php::get_array(config, name).unwrap_or(empty)
}

/// `convert()`; an `InvalidConfigurationException` for what Panda would
/// silently accept.
pub fn convert(config: &PhpArray) -> Result<PhpArray, Error> {
    let empty = PhpArray::new();
    let mut utilities = PhpArray::new();
    for (name, utility) in section(config, "utilities", &empty) {
        let utility = utility.as_array().unwrap_or(&empty);
        let converted = convert_utility(&key_text(name)?, utility)?;
        utilities.insert(name.clone(), converted.into());
    }
    let preset = panda_config::create(&php_array! { "utilities" => utilities.clone() });
    let conditions = section(config, "conditions", &empty);
    for (name, condition) in conditions {
        let parts: Vec<&Value> = match condition {
            Value::Array(parts) => parts.values().collect(),
            part => vec![part],
        };
        for part in parts {
            assert_condition(&key_text(name)?, part)?;
        }
    }

    let project_breakpoints = section(config, "breakpoints", &empty);
    assert_breakpoints(project_breakpoints, section(&preset, "utilities", &empty))?;
    let preset_breakpoints = php::path_array(&preset, ["theme", "breakpoints"]);
    let breakpoints = if project_breakpoints.is_empty() {
        &preset_breakpoints
    } else {
        project_breakpoints
    };

    let mut converter = Converter::default();
    converter.condition_keys.push("base".to_owned());
    for name in breakpoints.keys() {
        let name = key_text(name)?;
        converter
            .values
            .insert(format!("breakpoints.{name}"), Value::Null);
        converter
            .values
            .insert(format!("sizes.breakpoint-{name}"), Value::Null);
        converter.condition_keys.push(name.into_owned());
    }
    let preset_conditions = section(&preset, "conditions", &empty);
    let added = preset_conditions
        .keys()
        .filter(|name| !conditions.contains_key(name));
    for name in conditions.keys().chain(added) {
        converter
            .condition_keys
            .push(format!("_{}", key_text(name)?));
    }
    let tokens = converter.categories(section(config, "tokens", &empty))?;
    converter.semantic = true;
    let semantic_tokens = converter.categories(section(config, "semantic_tokens", &empty))?;
    converter.assert_references()?;

    let mut theme = PhpArray::new();
    for (name, section) in [
        ("tokens", &tokens),
        ("semanticTokens", &semantic_tokens),
        ("breakpoints", project_breakpoints),
    ] {
        if !section.is_empty() {
            theme.insert(Key::from(name), section.clone().into());
        }
    }
    let preflight =
        php::get_array(config, "preflight").map_or(Value::Bool(false), convert_preflight);
    Ok(php_array! {
        "conditions" => conditions.clone(),
        "utilities" => utilities,
        "theme" => theme,
        "preflight" => preflight,
    })
}

/// A condition is a selector with `&`, or an at-rule.
fn assert_condition(name: &str, part: &Value) -> Result<(), Error> {
    if let Value::String(part) = part
        && (part.as_bytes().contains(&b'&') || part.as_bytes().starts_with(b"@"))
    {
        return Ok(());
    }
    Err(Error::invalid_configuration(format!(
        "The \"{name}\" condition must contain \"&\" or start with \"@\", {} given.",
        php::json_encode_unescaped(part)
    )))
}

/// A breakpoint has not the name of a property or of a shorthand.
fn assert_breakpoints(breakpoints: &PhpArray, utilities: &PhpArray) -> Result<(), Error> {
    let mut reserved = HashSet::new();
    for (property, utility) in utilities {
        reserved.insert(key_text(property)?.into_owned());
        let shorthand = utility
            .as_array()
            .and_then(|utility| php::get(utility, "shorthand"));
        reserved.extend(php::texts(shorthand)?);
    }
    for name in breakpoints.keys() {
        let name = key_text(name)?;
        if reserved.contains(&*name) {
            return Err(Error::invalid_configuration(format!(
                "The \"{name}\" breakpoint has the same name as a CSS property or shorthand."
            )));
        }
    }
    Ok(())
}

/// `convertPreflight()`.
fn convert_preflight(preflight: &PhpArray) -> Value {
    let enabled = php::get(preflight, "enabled").is_some_and(Value::is_truthy);
    match php::get(preflight, "scope") {
        Some(scope) if enabled => php_array! {
            "scope" => scope.clone(),
            "level" => php::get(preflight, "level").cloned().unwrap_or_else(|| "parent".into()),
        }
        .into(),
        _ => Value::Bool(enabled),
    }
}

/// `convertUtility()`.
fn convert_utility(name: &str, utility: &PhpArray) -> Result<PhpArray, Error> {
    let mut converted = PhpArray::new();
    if let Some(class_name) = php::get(utility, "class_name") {
        converted.insert(Key::from("className"), class_name.clone());
    }
    let Some(values) = php::get(utility, "values") else {
        return Ok(converted);
    };
    match values {
        Value::String(category) => {
            let category = category.to_string_lossy();
            if !CATEGORIES.contains(&&*category) {
                return Err(Error::invalid_configuration(format!(
                    "The \"{name}\" utility takes its values from the unknown token category \"{category}\".{}",
                    did_you_mean(&category, CATEGORIES)
                )));
            }
        }
        Value::Array(values) if values.values().all(is_css_value) => {}
        _ => {
            return Err(Error::invalid_configuration(format!(
                "The values of the \"{name}\" utility must be a token category, a list of values or a map of names to values, {} given.",
                php::json_encode_unescaped(values)
            )));
        }
    }
    converted.insert(Key::from("values"), values.clone());
    Ok(converted)
}

const fn is_css_value(value: &Value) -> bool {
    matches!(value, Value::String(_) | Value::Int(_) | Value::Float(_))
}

/// The state of `convertCategories()`.
#[derive(Default)]
struct Converter {
    semantic: bool,
    /// Every token value, by name.
    values: IndexMap<String, Value>,
    condition_keys: Vec<String>,
}

impl Converter {
    /// `convertCategories()`.
    fn categories(&mut self, categories: &PhpArray) -> Result<PhpArray, Error> {
        let mut converted = PhpArray::new();
        for (key, tokens) in categories {
            let category = key_text(key)?;
            if !CATEGORIES.contains(&&*category) {
                return Err(Error::invalid_configuration(format!(
                    "Unknown token category \"{category}\".{}",
                    did_you_mean(&category, CATEGORIES)
                )));
            }
            let mut path = vec![category.into_owned()];
            converted.insert(key.clone(), self.token(tokens, &mut path)?.into());
        }
        Ok(converted)
    }

    /// `convertToken()`; the first part of the path is the category.
    fn token(&mut self, token: &Value, path: &mut Vec<String>) -> Result<PhpArray, Error> {
        let parts: Vec<&str> = path
            .iter()
            .map(String::as_str)
            .filter(|part| *part != "DEFAULT")
            .collect();
        let name = parts.join(".");
        let Value::Array(group) = token else {
            return self.value(token, name, &path[0]);
        };
        // Panda's form, { value: ..., description: ... }
        if let Some(value) = group.get(&Key::from("value")) {
            return self.value(value, name, &path[0]);
        }
        let is_conditional = self.semantic && group.contains_key(&Key::from("base"));
        let is_list_value =
            group.is_list() && LIST_CATEGORIES.contains(&&*path[0]) && path.len() > 1;
        if is_conditional || is_list_value {
            return self.value(token, name, &path[0]);
        }
        let mut converted = PhpArray::new();
        for (key, child) in group {
            path.push(key_text(key)?.into_owned());
            let child = self.token(child, path)?;
            path.pop();
            converted.insert(key.clone(), child.into());
        }
        Ok(converted)
    }

    /// `convertValue()`.
    fn value(&mut self, value: &Value, name: String, category: &str) -> Result<PhpArray, Error> {
        if self.semantic
            && let Value::Array(conditions) = value
            && conditions.contains_key(&Key::from("base"))
        {
            self.assert_conditions(conditions, &name, category)?;
        } else {
            assert_value(value, &name, category)?;
        }
        self.values.insert(name, value.clone());
        Ok(php_array! { "value" => value.clone() })
    }

    /// `assertConditions()`.
    fn assert_conditions(
        &self,
        conditions: &PhpArray,
        name: &str,
        category: &str,
    ) -> Result<(), Error> {
        for (key, value) in conditions {
            let key = key_text(key)?;
            if !self.condition_keys.iter().any(|known| *known == key) {
                let known = self.condition_keys.iter().map(String::as_str);
                return Err(Error::invalid_configuration(format!(
                    "The \"{name}\" token uses the unknown condition \"{key}\".{}",
                    did_you_mean(&key, known)
                )));
            }
            if let Value::Array(nested) = value
                && !(object_example(category).is_some() && is_composite(value))
            {
                self.assert_conditions(nested, name, category)?;
            }
        }
        Ok(())
    }

    /// Every reference names a token, and no token refers to itself.
    fn assert_references(&self) -> Result<(), Error> {
        let mut references: IndexMap<&str, Vec<String>> = IndexMap::new();
        for (name, value) in &self.values {
            let found = references_of(value)?;
            for reference in &found {
                if !self.values.contains_key(reference) {
                    let known = self.values.keys().map(String::as_str);
                    return Err(Error::invalid_configuration(format!(
                        "The \"{name}\" token references the unknown token \"{reference}\".{}",
                        did_you_mean(reference, known)
                    )));
                }
            }
            if !found.is_empty() {
                references.insert(name, found);
            }
        }
        assert_no_cycle(&references)
    }
}

/// The value of a token is a scalar, or a list or an object of its category.
fn assert_value(value: &Value, name: &str, category: &str) -> Result<(), Error> {
    if let Value::Array(items) = value {
        if items.is_list() {
            if LIST_CATEGORIES.contains(&category) {
                return Ok(());
            }
        } else if let Some(example) = object_example(category) {
            if is_composite(value) {
                return Ok(());
            }
            return Err(Error::invalid_configuration(format!(
                "The value of the \"{name}\" token must be a string or an object like {example}, {} given.",
                php::json_encode_unescaped(value)
            )));
        }
    }
    if is_css_value(value) {
        return Ok(());
    }
    Err(Error::invalid_configuration(format!(
        "The value of the \"{name}\" token must be a string or a number, {} given.",
        value.debug_type()
    )))
}

/// `references()`: the tokens named in `{colors.red.500}` and
/// `token(colors.red.500)`, without their color mix opacity.
fn references_of(value: &Value) -> Result<Vec<String>, Error> {
    let mut references = Vec::new();
    match value {
        Value::Array(items) => {
            for item in items.values() {
                references.extend(references_of(item)?);
            }
        }
        Value::String(value) => {
            preg::replace_callback(
                r"/\{([^}]*)\}|token\(([^,)]+)/",
                text(value.as_bytes())?,
                |groups| {
                    let reference = groups[1..].iter().find(|group| !group.is_empty());
                    let reference = reference.map_or("", |group| {
                        group.trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0'])
                    });
                    let name = reference.split('/').next().unwrap_or_default();
                    references.push(name.to_owned());
                    String::new()
                },
            );
        }
        _ => {}
    }
    Ok(references)
}

/// `assertNoCycle()`.
fn assert_no_cycle(references: &IndexMap<&str, Vec<String>>) -> Result<(), Error> {
    let mut done: HashSet<&str> = HashSet::new();
    for name in references.keys() {
        // the tokens that lead to the current one, each with the references
        // left to visit
        let mut stack: Vec<(&str, slice::Iter<'_, String>)> = Vec::new();
        let mut next = Some(*name);
        loop {
            if let Some(name) = next.take()
                && !done.contains(name)
            {
                if let Some(position) = stack.iter().position(|(visited, _)| *visited == name) {
                    let mut cycle: Vec<&str> =
                        stack[position..].iter().map(|(name, _)| *name).collect();
                    cycle.push(name);
                    return Err(Error::invalid_configuration(format!(
                        "Circular token reference: \"{}\".",
                        cycle.join(" -> ")
                    )));
                }
                let found = references.get(name).map_or(&[][..], Vec::as_slice);
                stack.push((name, found.iter()));
            }
            let Some((name, left)) = stack.last_mut() else {
                break;
            };
            next = left.next().map(String::as_str);
            if next.is_none() {
                done.insert(name);
                stack.pop();
            }
        }
    }
    Ok(())
}
