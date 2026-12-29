//! Port of `Symfony\UX\Css\Engine\Token` (internal): Panda's `Token`
//! (packages/token-dictionary/src/token.ts).
//!
//! Upstream keeps what it computes for a token in the `$extensions` array;
//! here each extension the engine reads is a field.
//!
//! Upstream: symfony/ux-css src/Engine/Token.php

use indexmap::IndexMap;
use php_value::{PhpArray, Value};

use crate::engine::{js_value, tokens};
use crate::exception::Error;
use crate::php;

/// `extensions['colorPalette']`, `extensions['colorPaletteRoots']` and
/// `extensions['colorPaletteTokenKeys']`.
#[derive(Debug, Clone)]
pub struct ColorPalette {
    /// `colorPaletteRoots`.
    pub roots: Vec<Vec<String>>,
    /// `colorPaletteTokenKeys`.
    pub token_keys: Vec<Vec<String>>,
}

/// `Token`.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "the extensions of a token")]
pub struct Token {
    /// `$name`.
    pub name: String,
    /// `$value`.
    pub value: Value,
    /// `$path`.
    pub path: Vec<String>,
    /// `$originalValue`.
    pub original_value: Value,
    /// `extensions['category']`.
    pub category: Option<String>,
    /// `extensions['prop']`.
    pub prop: String,
    /// `extensions['condition']`.
    pub condition: String,
    /// `extensions['conditions']`.
    pub conditions: Value,
    /// `extensions['theme']`.
    pub has_theme: bool,
    /// `extensions['isDefault']`.
    pub is_default: bool,
    /// `extensions['isVirtual']`.
    pub is_virtual: bool,
    /// `extensions['originalPath']`, with `extensions['isNegative']`.
    pub negated_path: Option<Vec<String>>,
    /// `extensions['var']`.
    pub var: Option<String>,
    /// `extensions['varRef']`.
    pub var_ref: Option<String>,
    /// The color palettes the token belongs to.
    pub color_palette: Option<ColorPalette>,
    /// `extensions['references']`: the place of each token in the
    /// dictionary, indexed by the reference.
    pub references: IndexMap<String, usize>,
}

impl Token {
    /// `new Token($name, $value, $path, $extensions)`: `path` starts with
    /// the category.
    #[must_use]
    pub fn new(name: String, value: Value, path: Vec<String>, prop: String) -> Self {
        Self {
            name,
            original_value: value.clone(),
            value,
            category: path.first().cloned(),
            path,
            prop,
            condition: "base".to_owned(),
            conditions: Value::Null,
            has_theme: false,
            is_default: false,
            is_virtual: false,
            negated_path: None,
            var: None,
            var_ref: None,
            color_palette: None,
            references: IndexMap::new(),
        }
    }

    /// The `extensions` that the config of a token sets.
    pub(crate) fn configure(&mut self, extensions: &PhpArray) -> Result<(), Error> {
        let is_truthy = |key| php::get(extensions, key).is_some_and(Value::is_truthy);
        if let Some(condition) = php::get(extensions, "condition") {
            self.condition = js_value::to_string(condition)?;
        }
        if let Some(conditions) = php::get(extensions, "conditions") {
            self.conditions = conditions.clone();
        }
        self.has_theme = php::get(extensions, "theme").is_some();
        self.is_default = is_truthy("isDefault");
        self.is_virtual = is_truthy("isVirtual");
        Ok(())
    }

    /// `copy()`.
    #[must_use]
    pub fn copy(&self) -> Self {
        let mut copy = self.clone();
        copy.original_value = self.value.clone();
        copy
    }

    /// `isConditional()`.
    #[must_use]
    pub fn is_conditional(&self) -> bool {
        js_value::is_truthy(&self.conditions)
    }

    /// `isComposite()`.
    #[must_use]
    pub fn is_composite(&self) -> bool {
        tokens::is_composite(&self.original_value)
    }

    /// Whether the token is in the `colors` category.
    pub(crate) fn is_color(&self) -> bool {
        self.category.as_deref() == Some("colors")
    }
}
