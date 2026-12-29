//! Port of `Symfony\UX\Css\Validation\StyleValidator` (internal).
//!
//! It accepts what the TypeScript types Panda generates accept for the same
//! config, and a few v1 rules on top: a port of `generateStyleProps()` and
//! `generatePropTypes()` (packages/generator/src/artifacts/types). A value
//! type is a union of literals, open strings, numbers, booleans and
//! `var(--*)`, widened by the escape hatch in strict modes.
//!
//! Upstream: symfony/ux-css src/Validation/StyleValidator.php

use std::iter;
#[expect(
    clippy::disallowed_types,
    reason = "the engine is shared with the node visitor and the generator, as PHP shares objects"
)]
use std::sync::Arc;
use std::sync::{LazyLock, Mutex, OnceLock};

use indexmap::{IndexMap, IndexSet};
use php_value::{PhpArray, Value};

use crate::engine::js_value::{key_text, text};
use crate::engine::{Engine, Tokens};
use crate::exception::Error;
use crate::php;
use crate::resources::CSS_TYPES;
use crate::validation::suggestion::did_you_mean;

/// `UNSAFE`.
const UNSAFE: &str = r#"cannot contain ";", "{", "}", "\", quotes, "<" or a CSS comment"#;
/// `UNSAFE_VALUE`.
const UNSAFE_VALUE: &str = r#"cannot contain ";", "{", "}", "\", "<", a CSS comment, a line break inside a string or a quote that does not open and close a string"#;
/// `CSS_WIDE_KEYWORDS`.
const CSS_WIDE_KEYWORDS: [&str; 5] = ["inherit", "initial", "unset", "revert", "revert-layer"];
/// `STRICT_PROPERTIES`: Panda's `strictPropertyList`
/// (packages/generator/src/artifacts/types/style-props.ts).
const STRICT_PROPERTIES: [&str; 62] = [
    "alignContent",
    "alignItems",
    "alignSelf",
    "all",
    "animationComposition",
    "animationDirection",
    "animationFillMode",
    "appearance",
    "backfaceVisibility",
    "backgroundAttachment",
    "backgroundClip",
    "borderCollapse",
    "borderBlockEndStyle",
    "borderBlockStartStyle",
    "borderBlockStyle",
    "borderBottomStyle",
    "borderInlineEndStyle",
    "borderInlineStartStyle",
    "borderInlineStyle",
    "borderLeftStyle",
    "borderRightStyle",
    "borderTopStyle",
    "boxDecorationBreak",
    "boxSizing",
    "breakAfter",
    "breakBefore",
    "breakInside",
    "captionSide",
    "clear",
    "columnFill",
    "columnRuleStyle",
    "contentVisibility",
    "direction",
    "display",
    "emptyCells",
    "flexDirection",
    "flexWrap",
    "float",
    "fontKerning",
    "forcedColorAdjust",
    "isolation",
    "lineBreak",
    "mixBlendMode",
    "objectFit",
    "outlineStyle",
    "overflow",
    "overflowX",
    "overflowY",
    "overflowBlock",
    "overflowInline",
    "overflowWrap",
    "pointerEvents",
    "position",
    "resize",
    "scrollBehavior",
    "touchAction",
    "transformBox",
    "transformStyle",
    "userSelect",
    "visibility",
    "wordBreak",
    "writingMode",
];

/// `cssTypes()['properties']`.
static CSS_PROPERTIES: LazyLock<IndexSet<String>> = LazyLock::new(|| {
    php::texts(CSS_TYPES.get(&"properties".into()))
        .unwrap_or_default()
        .into_iter()
        .collect()
});

/// What a value may be.
#[derive(Debug, Clone, Default)]
#[expect(clippy::struct_excessive_bools, reason = "the members of a union type")]
struct ValueType {
    literals: IndexSet<String>,
    string: bool,
    number: bool,
    boolean: bool,
    css_vars: bool,
}

impl ValueType {
    /// `self::type(literals: $literals)`.
    fn literals(literals: impl IntoIterator<Item = String>) -> Self {
        Self {
            literals: literals.into_iter().collect(),
            ..Self::default()
        }
    }

    /// `self::type(string: true, number: true)`.
    fn any() -> Self {
        Self {
            string: true,
            number: true,
            ..Self::default()
        }
    }

    /// `union()`.
    fn union<const N: usize>(types: [Option<Self>; N]) -> Option<Self> {
        types.into_iter().flatten().reduce(|mut union, other| {
            union.literals.extend(other.literals);
            union.string |= other.string;
            union.number |= other.number;
            union.boolean |= other.boolean;
            union.css_vars |= other.css_vars;
            union
        })
    }

    /// `cssType()`: the type of a CSS property.
    fn css(property: &str) -> Result<Self, Error> {
        let Some(css_type) =
            php::get_array(&CSS_TYPES, "types").and_then(|types| php::get_array(types, property))
        else {
            return Ok(Self::any());
        };
        let is_true = |name| php::get(css_type, name).is_some_and(Value::is_truthy);
        Ok(Self {
            string: is_true("string"),
            number: is_true("number"),
            ..Self::literals(php::texts(php::get(css_type, "keywords"))?)
        })
    }

    /// `acceptsString()`.
    fn accepts_string(&self, value: &str) -> bool {
        self.literals.contains(value)
            || self.string
            || (self.css_vars && value.starts_with("var(--") && value.ends_with(')'))
    }

    /// `accepts()`.
    fn accepts(&self, hatch: bool, value: &Value) -> Result<bool, Error> {
        let value = match value {
            Value::Bool(_) => return Ok(self.boolean),
            Value::Int(_) | Value::Float(_) => return Ok(self.number),
            Value::String(value) => text(value.as_bytes())?,
            _ => return Ok(false),
        };
        if self.accepts_string(value) {
            return Ok(true);
        }
        if !hatch {
            return Ok(false);
        }
        // `/^\[.*\]$/s`
        if value.starts_with('[') && value.strip_suffix('\n').unwrap_or(value).ends_with(']') {
            return Ok(true);
        }
        // WithColorOpacityModifier and WithImportant only apply when every
        // member of the type is a string
        if self.boolean || self.number {
            return Ok(false);
        }
        let is_important = ["!", "!important", " !", " !important"]
            .iter()
            .filter_map(|important| value.strip_suffix(important))
            .any(|value| self.accepts_string(value));
        Ok(is_important
            || value
                .match_indices('/')
                .any(|(position, _)| self.accepts_string(&value[..position])))
    }
}

/// `valueType()`'s result.
#[derive(Debug)]
struct ValueRule {
    value_type: ValueType,
    hatch: bool,
    category: Option<String>,
}

/// `valuesOf()`'s result.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "the array of upstream")]
pub struct PropertyValues {
    /// The property a shorthand stands for.
    pub property: String,
    /// The token category the property takes its values from.
    pub category: Option<String>,
    /// The values, sorted.
    pub literals: Vec<String>,
    /// Whether it takes numbers.
    pub number: bool,
    /// Whether it takes booleans.
    pub boolean: bool,
}

/// `StyleValidator`.
#[derive(Debug)]
#[expect(clippy::struct_excessive_bools, reason = "the options of upstream")]
#[expect(
    clippy::disallowed_types,
    reason = "the engine and the rules of each property are shared, as PHP shares them"
)]
pub struct StyleValidator {
    engine: Arc<Engine>,
    strict_tokens: bool,
    strict_property_values: bool,
    properties: OnceLock<IndexSet<String>>,
    conditions: OnceLock<IndexSet<String>>,
    value_types: Mutex<IndexMap<String, Arc<ValueRule>>>,
}

/// `strpbrk($text, ';{}\\<')`, or a CSS comment.
fn is_unsafe(text: &str) -> bool {
    text.contains([';', '{', '}', '\\', '<']) || text.contains("/*") || text.contains("*/")
}

/// `hasUnbalancedQuotes()`: quotes are only accepted around complete CSS
/// strings, which cannot hold a line break.
fn has_unbalanced_quotes(mut text: &str) -> bool {
    while let Some(open) = text.find(['"', '\'']) {
        let quote = char::from(text.as_bytes()[open]);
        let rest = &text[open + 1..];
        match rest.find([quote, '\n', '\r', '\x0c']) {
            Some(close) if rest[close..].starts_with(quote) => text = &rest[close + 1..],
            _ => return true,
        }
    }
    false
}

/// `assertSafe()`.
fn assert_safe(key: &str, value: &Value) -> Result<(), Error> {
    match value {
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(()),
        Value::String(value) => {
            let value = text(value.as_bytes())?;
            if is_unsafe(value) || has_unbalanced_quotes(value) {
                return Err(Error::InvalidStyle(format!(
                    "The value of \"{key}\" {UNSAFE_VALUE}, \"{value}\" given."
                )));
            }
            Ok(())
        }
        _ => Err(Error::InvalidStyle(format!(
            "The value of \"{key}\" must be a string, a number or a boolean, \"{}\" given.",
            value.debug_type()
        ))),
    }
}

/// `array_map(strval(...), array_keys($array))`.
fn key_texts(array: &PhpArray) -> Result<Vec<String>, Error> {
    array
        .keys()
        .map(|key| key_text(key).map(Into::into))
        .collect()
}

fn sorted<'a>(names: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut names: Vec<String> = names.into_iter().cloned().collect();
    names.sort_unstable();
    names
}

impl StyleValidator {
    /// `new StyleValidator($engine)`: strict tokens and property values.
    #[must_use]
    #[expect(clippy::disallowed_types, reason = "see the field")]
    pub fn new(engine: Arc<Engine>) -> Self {
        Self {
            engine,
            strict_tokens: true,
            strict_property_values: true,
            properties: OnceLock::new(),
            conditions: OnceLock::new(),
            value_types: Mutex::default(),
        }
    }

    /// `strictTokens: $strict`.
    #[must_use]
    pub const fn strict_tokens(mut self, strict: bool) -> Self {
        self.strict_tokens = strict;
        self
    }

    /// `strictPropertyValues: $strict`.
    #[must_use]
    pub const fn strict_property_values(mut self, strict: bool) -> Self {
        self.strict_property_values = strict;
        self
    }

    /// `validate()`; an `InvalidStyleException` for a style hash that the
    /// types refuse.
    pub fn validate(&self, styles: &PhpArray) -> Result<(), Error> {
        for (key, value) in styles {
            let key = &*key_text(key)?;
            if is_unsafe(key) || key.contains(['"', '\'']) {
                return Err(Error::InvalidStyle(format!("The key \"{key}\" {UNSAFE}.")));
            }
            if key == "base" {
                return Err(Error::InvalidStyle("\"base\" can only be used inside a conditional value, like { color: { base: 'red', _hover: 'blue' } }.".to_owned()));
            }
            if key.starts_with("--") {
                self.validate_conditional_value(key, value, false)?;
                continue;
            }
            if self.conditions()?.contains(key)
                || key.starts_with('&')
                || key.ends_with('&')
                || key.starts_with('@')
            {
                match value {
                    Value::Null => {}
                    Value::Array(value) if !php::is_filled_list(value) => self.validate(value)?,
                    _ => {
                        return Err(Error::InvalidStyle(format!(
                            "The \"{key}\" condition must hold a hash of styles."
                        )));
                    }
                }
                continue;
            }
            if !self.properties()?.contains(key) {
                return Err(self.unknown_key(key)?);
            }
            self.validate_conditional_value(key, value, true)?;
        }
        Ok(())
    }

    /// The exception for a key that is neither a property nor a condition.
    fn unknown_key(&self, key: &str) -> Result<Error, Error> {
        let conditions = self.conditions()?.iter().map(String::as_str);
        let (kind, suggestion) = if key.starts_with('_') {
            ("condition", did_you_mean(key, conditions))
        } else {
            // propertyAndBreakpointNames()
            let breakpoints = conditions.filter(|name| !name.starts_with('_'));
            let properties = self.properties()?.iter().map(String::as_str);
            ("property", did_you_mean(key, properties.chain(breakpoints)))
        };
        Ok(Error::InvalidStyle(format!(
            "Unknown {kind} \"{key}\".{suggestion}"
        )))
    }

    /// `propertyNames()`: the keys accepted as properties, sorted.
    pub fn property_names(&self) -> Result<Vec<String>, Error> {
        Ok(sorted(self.properties()?))
    }

    /// `conditionKeys()`: the conditions and breakpoints accepted as keys,
    /// sorted.
    pub fn condition_keys(&self) -> Result<Vec<String>, Error> {
        Ok(sorted(self.conditions()?))
    }

    /// `tokens()`.
    pub fn tokens(&self) -> Result<&Tokens, Error> {
        self.engine.tokens()
    }

    /// `valuesOf()`.
    pub fn values_of(&self, key: &str) -> Result<PropertyValues, Error> {
        let rule = self.rule(key)?;
        Ok(PropertyValues {
            property: self.engine.utilities()?.resolve_shorthand(key).to_owned(),
            category: rule.category.clone(),
            literals: sorted(&rule.value_type.literals),
            number: rule.value_type.number,
            boolean: rule.value_type.boolean,
        })
    }

    /// `validateConditionalValue()`; `typed` is false for a CSS variable,
    /// which takes any safe scalar.
    fn validate_conditional_value(
        &self,
        key: &str,
        value: &Value,
        typed: bool,
    ) -> Result<(), Error> {
        let validate_scalar = |value: &Value| {
            assert_safe(key, value)?;
            if typed {
                self.validate_scalar(key, value)
            } else {
                Ok(())
            }
        };
        let values = match value {
            Value::Null => return Ok(()),
            Value::Array(values) => values,
            value => return validate_scalar(value),
        };
        if values.is_list() {
            return values
                .values()
                .filter(|item| !item.is_null())
                .try_for_each(validate_scalar);
        }
        for (condition, conditional) in values {
            let condition = &*key_text(condition)?;
            let conditions = self.conditions()?;
            if condition != "base" && !conditions.contains(condition) {
                let known = iter::once("base").chain(conditions.iter().map(String::as_str));
                let suggestion = did_you_mean(condition, known);
                return Err(Error::InvalidStyle(format!(
                    "Unknown condition \"{condition}\" in the value of \"{key}\".{suggestion}"
                )));
            }
            self.validate_conditional_value(key, conditional, typed)?;
        }
        Ok(())
    }

    /// `validateScalar()`.
    fn validate_scalar(&self, key: &str, value: &Value) -> Result<(), Error> {
        let string = match value {
            Value::String(value) => Some(text(value.as_bytes())?),
            _ => None,
        };
        if string.is_some_and(|value| CSS_WIDE_KEYWORDS.contains(&value)) {
            return Ok(());
        }
        let rule = self.rule(key)?;
        if rule.value_type.accepts(rule.hatch, value)? {
            return Ok(());
        }
        let shown = string.map_or_else(|| php::json_encode(value), str::to_owned);
        let mut suggestion = string.map_or_else(String::new, |value| {
            did_you_mean(value, rule.value_type.literals.iter().map(String::as_str))
        });
        let Some(category) = &rule.category else {
            return Err(Error::InvalidStyle(format!(
                "Invalid value \"{shown}\" for \"{key}\".{suggestion}"
            )));
        };
        if suggestion.is_empty() && string.is_some() && rule.hatch {
            suggestion = format!(" Write a raw value between brackets, like \"[{shown}]\".");
        }
        Err(Error::InvalidStyle(format!(
            "Unknown {category} token \"{shown}\".{suggestion}"
        )))
    }

    /// `$this->valueTypes[$key] ??= $this->valueType($key)`.
    #[expect(clippy::disallowed_types, reason = "see the field")]
    #[expect(clippy::unwrap_used, reason = "no code panics while it holds the lock")]
    fn rule(&self, key: &str) -> Result<Arc<ValueRule>, Error> {
        if let Some(rule) = self.value_types.lock().unwrap().get(key) {
            return Ok(Arc::clone(rule));
        }
        let rule = Arc::new(self.value_type(key)?);
        (self.value_types.lock().unwrap()).insert(key.to_owned(), Arc::clone(&rule));
        Ok(rule)
    }

    /// `valueType()`.
    fn value_type(&self, key: &str) -> Result<ValueRule, Error> {
        let property = self.engine.utilities()?.resolve_shorthand(key);
        let strict_key = STRICT_PROPERTIES.contains(&key);
        let strict_property = STRICT_PROPERTIES.contains(&property);
        let (utility_type, category) = self.utility_type(property)?;
        let css_type = if CSS_PROPERTIES.contains(property) {
            Some(ValueType::css(property)?)
        } else {
            None
        };
        let css_vars = ValueType {
            css_vars: true,
            ..ValueType::default()
        };
        let value_type = if utility_type.is_some() {
            let css_type = css_type.filter(|_| !strict_key && !self.strict_tokens);
            ValueType::union([utility_type, Some(css_vars), css_type])
        } else {
            ValueType::union([strict_key.then_some(css_vars), css_type])
        }
        .unwrap_or_else(ValueType::any);
        if self.strict_property_values && strict_property {
            return Ok(ValueRule {
                value_type: ValueType {
                    string: false,
                    number: false,
                    ..value_type
                },
                hatch: true,
                category: None,
            });
        }
        if self.strict_tokens {
            return Ok(ValueRule {
                value_type,
                hatch: true,
                category,
            });
        }
        Ok(ValueRule {
            value_type: ValueType {
                string: true,
                ..value_type
            },
            hatch: false,
            category: None,
        })
    }

    /// `utilityType()`: port of `Utility::assignPropertyType()`, the values
    /// a utility declares, if any.
    fn utility_type(&self, property: &str) -> Result<(Option<ValueType>, Option<String>), Error> {
        let tokens = self.engine.tokens()?;
        let config = php::get_array(self.engine.config(), "utilities")
            .and_then(|utilities| php::get_array(utilities, property));
        let color_palettes = if property == "colorPalette" {
            tokens.color_palette_names()
        } else {
            Vec::new()
        };
        if config.is_none() && color_palettes.is_empty() {
            return Ok((None, None));
        }
        let names = |category: &str| {
            tokens
                .category_values(category)
                .map_or_else(Vec::new, |values| values.keys().cloned().collect())
        };
        let mut category = None;
        let mut literals: Vec<String> = Vec::new();
        if color_palettes.is_empty() {
            match config.and_then(|config| php::get(config, "values")) {
                Some(Value::String(values)) => {
                    let values = text(values.as_bytes())?;
                    category = Some(values.to_owned());
                    literals = names(values);
                }
                Some(Value::Array(values)) if php::get(values, "__function").is_some() => {
                    let empty = PhpArray::new();
                    for key in key_texts(php::get_array(values, "probe").unwrap_or(&empty))? {
                        if let Some(key_category) = key.strip_prefix("__category:") {
                            category.get_or_insert_with(|| key_category.to_owned());
                            literals.extend(names(key_category));
                        } else {
                            literals.push(key);
                        }
                    }
                }
                Some(Value::Array(values)) if values.is_list() => {
                    literals = values.values().map(php::strval).collect::<Result<_, _>>()?;
                }
                Some(Value::Array(values)) => {
                    if let Some(values_type) = php::get(values, "type") {
                        let is_boolean = values_type.identical(&Value::from("boolean"));
                        let boolean = is_boolean.then(|| ValueType {
                            boolean: true,
                            ..ValueType::default()
                        });
                        return Ok((boolean, None));
                    }
                    literals = key_texts(values)?;
                }
                _ => {}
            }
        } else {
            literals.extend(color_palettes.into_iter().map(str::to_owned));
        }
        let category = category.filter(|_| !literals.is_empty());
        let mut value_type = (!literals.is_empty()).then(|| ValueType::literals(literals));
        // the config of colorPalette was replaced by its names
        let declared = config
            .filter(|_| property != "colorPalette" || tokens.color_palette_names().is_empty());
        if !self.strict_tokens
            && let Some(config) = declared
            && let Some(property) = php::get_text(config, "property")?
        {
            value_type = ValueType::union([value_type, Some(ValueType::css(property)?)]);
        }
        Ok((value_type, category))
    }

    /// `properties()`.
    fn properties(&self) -> Result<&IndexSet<String>, Error> {
        if let Some(properties) = self.properties.get() {
            return Ok(properties);
        }
        let mut properties = CSS_PROPERTIES.clone();
        if let Some(utilities) = php::get_array(self.engine.config(), "utilities") {
            for (property, utility) in utilities {
                properties.insert(key_text(property)?.into_owned());
                let shorthands = utility
                    .as_array()
                    .and_then(|utility| php::get(utility, "shorthand"));
                properties.extend(php::texts(shorthands)?);
            }
        }
        if !self.engine.tokens()?.color_palette_names().is_empty() {
            properties.insert("colorPalette".to_owned());
        }
        Ok(self.properties.get_or_init(|| properties))
    }

    /// The names `isCondition()` accepts.
    fn conditions(&self) -> Result<&IndexSet<String>, Error> {
        if let Some(conditions) = self.conditions.get() {
            return Ok(conditions);
        }
        let conditions = self.engine.conditions()?.names();
        let conditions = conditions.map(str::to_owned).collect();
        Ok(self.conditions.get_or_init(|| conditions))
    }
}
