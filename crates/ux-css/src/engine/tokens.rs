//! Port of `Symfony\UX\Css\Engine\Tokens` (internal): Panda's
//! `TokenDictionary` and its computed view
//! (packages/token-dictionary/src/dictionary.ts).
//!
//! The transforms of the values are in [`values`], the references between
//! tokens in [`references`].
//!
//! Upstream: symfony/ux-css src/Engine/Tokens.php

mod references;
mod values;

use std::collections::HashMap;

use indexmap::IndexMap;
use php_value::{Key, PhpArray, Value};
pub use values::is_composite;

use crate::engine::js_value;
use crate::engine::token::{ColorPalette, Token};
use crate::exception::Error;
use crate::{php, preg};

/// A color that `colorMix()` mixed with transparent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorMix {
    /// `color`.
    pub color: String,
    /// `value`.
    pub value: String,
}

/// The options of `new Tokens()` that have a default.
#[derive(Debug, Clone, Default)]
pub struct TokensOptions {
    /// `$prefix`.
    pub prefix: String,
    /// `$hash`.
    pub hash: bool,
    /// `$colorPalette`: the `theme.colorPalette` section of a Panda config.
    pub color_palette: PhpArray,
}

/// `Tokens`.
#[derive(Debug, Clone, Default)]
#[expect(clippy::struct_field_names, reason = "the names of upstream")]
pub struct Tokens {
    prefix: String,
    /// Every token that was registered.
    tokens: Vec<Token>,
    /// `$allTokens`: places in `tokens`.
    all_tokens: Vec<usize>,
    /// `$byName`: places in `tokens`.
    by_name: HashMap<String, usize>,
    /// `$values`.
    values: HashMap<String, String>,
    /// `$valuesByCategory`.
    values_by_category: IndexMap<String, IndexMap<String, String>>,
    /// `$colorPalettes`.
    color_palettes: IndexMap<String, PhpArray>,
    /// `$vars`.
    vars: IndexMap<String, PhpArray>,
}

impl Tokens {
    /// `new Tokens($tokens, $semanticTokens, $breakpoints, $prefix, $hash, $colorPalette)`:
    /// `tokens` and `semantic_tokens` are the sections of the theme of a
    /// Panda config.
    pub fn new(
        tokens: &PhpArray,
        semantic_tokens: &PhpArray,
        breakpoints: &PhpArray,
        options: TokensOptions,
    ) -> Result<Self, Error> {
        if options.hash {
            return Err(Error::UnsupportedStyle(
                "Hashed token variables are not supported yet.".to_owned(),
            ));
        }
        let color_palette = &options.color_palette;
        if ["include", "exclude"]
            .iter()
            .any(|key| php::get(color_palette, key).is_some())
        {
            return Err(Error::UnsupportedStyle(
                "Filtering color palettes is not supported yet.".to_owned(),
            ));
        }
        let color_palettes = php::get(color_palette, "enabled").is_none_or(Value::is_truthy);

        let mut this = Self {
            prefix: options.prefix,
            ..Self::default()
        };
        this.register_tokens(tokens, semantic_tokens, breakpoints)?;
        this.add_negative_tokens();
        for token in this.all_tokens.clone() {
            let category = this.tokens[token].category.clone();
            this.transform_value(token, &|_, value| {
                values::transform_category_value(value, category.as_deref())
            })?;
            this.add_css_variable(token);
        }
        for token in this.all_tokens.clone() {
            let is_mix = this.tokens[token].is_color()
                && matches!(&this.tokens[token].value, Value::String(value) if value.as_bytes().contains(&b'/'));
            if is_mix {
                this.transform_value(token, &Self::mix_color_references)?;
            }
        }
        if color_palettes {
            for token in this.all_tokens.clone() {
                add_color_palette(&mut this.tokens[token]);
            }
        }
        this.add_conditional_tokens()?;
        this.add_references()?;
        for token in this.all_tokens.clone() {
            this.expand_token_references(token, &mut Vec::new())?;
        }
        if color_palettes {
            this.add_virtual_palette();
        }

        this.all_tokens.retain(
            |token| !matches!(&this.tokens[*token].value, Value::String(value) if value.as_bytes().is_empty()),
        );
        for token in this.all_tokens.clone() {
            this.add_conditional_css_variables(token)?;
        }
        for token in this.all_tokens.clone() {
            this.process_color_palette(token);
            this.process_value(token)?;
            this.process_vars(token);
        }
        Ok(this)
    }

    /// `getVar()`.
    #[must_use]
    pub fn get_var(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    /// `has()`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// `getVars()`: CSS variables and their value, indexed by condition
    /// (`base`, `_dark`, `md`, `_dark:md`…).
    #[must_use]
    pub const fn vars(&self) -> &IndexMap<String, PhpArray> {
        &self.vars
    }

    /// `getValue()`; a token whose value is null is no value.
    #[must_use]
    pub fn get_value(&self, name: &str) -> Option<&Value> {
        self.find(name)
            .map(|token| &token.value)
            .filter(|value| !value.is_null())
    }

    /// `getResolvedValue()`: the base value of a token, with the CSS
    /// variables it uses replaced by their value, or `None` when one has no
    /// value, like the virtual color palette.
    pub fn get_resolved_value(&self, name: &str) -> Result<Option<String>, Error> {
        if let Some(path) = self
            .find(name)
            .and_then(|token| token.negated_path.as_ref())
        {
            return Ok(self.get_resolved_value(&path.join("."))?.map(|value| {
                if preg::is_match("/^[0-9.]+[a-z%]*$/", &value) {
                    format!("-{value}")
                } else {
                    format!("calc({value} * -1)")
                }
            }));
        }
        self.get_var(name)
            .map(|value| self.resolve_vars(value))
            .transpose()
            .map(Option::flatten)
    }

    /// `getCategoryValues()`.
    #[must_use]
    pub fn category_values(&self, category: &str) -> Option<&IndexMap<String, String>> {
        self.values_by_category.get(category)
    }

    /// `getCategories()`.
    pub fn categories(&self) -> impl Iterator<Item = &str> {
        self.values_by_category.keys().map(String::as_str)
    }

    /// `getColorPalette()`: the CSS variables a `colorPalette` style sets,
    /// mapped to the palette colors.
    #[must_use]
    pub fn color_palette(&self, name: &str) -> Option<&PhpArray> {
        self.color_palettes.get(name)
    }

    /// `getColorPaletteNames()`.
    #[must_use]
    pub fn color_palette_names(&self) -> Vec<&str> {
        self.color_palettes.keys().map(String::as_str).collect()
    }

    /// `colorMix()`: port of `colorMix()` (packages/core/src/color-mix.ts):
    /// `red.300/50` mixes the `colors.red.300` token with transparent. The
    /// inner error is upstream's `invalid`, with its `value`.
    pub fn color_mix(&self, value: &str) -> Result<Result<ColorMix, String>, Error> {
        self.mix(value, |color| self.get_var(&format!("colors.{color}")))
    }

    /// `$byName[$name] ?? null`.
    fn find(&self, name: &str) -> Option<&Token> {
        self.by_name.get(name).map(|token| &self.tokens[*token])
    }

    /// `resolveVars()`.
    fn resolve_vars(&self, value: &str) -> Result<Option<String>, Error> {
        let base = self.vars.get("base");
        let mut resolved = true;
        let value = preg::try_replace_callback(r"/var\((--[^,)]+)\)/", value, |groups| {
            let name = groups.get(1).copied().unwrap_or_default();
            let var = match base.and_then(|vars| vars.get(&Key::from(name))) {
                Some(var) if var.is_scalar() => self.resolve_vars(&js_value::to_string(var)?)?,
                _ => None,
            };
            resolved &= var.is_some();
            Ok::<_, Error>(var.unwrap_or_default())
        })?;
        Ok(resolved.then_some(value))
    }

    /// `registerTokens()`.
    fn register_tokens(
        &mut self,
        tokens: &PhpArray,
        semantic_tokens: &PhpArray,
        breakpoints: &PhpArray,
    ) -> Result<(), Error> {
        let mut tokens = tokens.clone();
        let mut breakpoint_tokens = PhpArray::new();
        let mut sizes = php::get_array(&tokens, "sizes")
            .cloned()
            .unwrap_or_default();
        for (name, width) in breakpoints {
            let mut token = PhpArray::new();
            token.insert("value", width.clone());
            breakpoint_tokens.insert(name.clone(), Value::Array(token.clone()));
            sizes.insert(
                format!("breakpoint-{}", js_value::key_text(name)?),
                Value::Array(token),
            );
        }
        tokens.insert("breakpoints", Value::Array(breakpoint_tokens));
        tokens.insert("sizes", Value::Array(sizes));

        let empty = PhpArray::new();
        let mut leaves = Vec::new();
        values::walk(&tokens, &mut Vec::new(), &values::is_token, &mut leaves)?;
        for (path, token) in leaves {
            let (path, is_default) = filter_default(path);
            let config = values::assert_token(token)?;
            let value = config.get(&"value".into()).cloned().unwrap_or(Value::Null);
            let mut token = new_token(path, value);
            token.configure(php::get_array(config, "extensions").unwrap_or(&empty))?;
            token.is_default |= is_default;
            self.register_token(token);
        }

        let mut leaves = Vec::new();
        values::walk(
            semantic_tokens,
            &mut Vec::new(),
            &values::is_token,
            &mut leaves,
        )?;
        for (path, token) in leaves {
            let (path, is_default) = filter_default(path);
            let config = values::assert_token(token)?;
            let mut conditions = config.get(&"value".into()).cloned().unwrap_or(Value::Null);
            if matches!(conditions, Value::String(_)) || is_composite(&conditions) {
                let mut base = PhpArray::new();
                base.insert("base", conditions);
                conditions = Value::Array(base);
            }
            let value = conditions
                .as_array()
                .and_then(|conditions| php::get(conditions, "base"))
                .filter(|base| js_value::is_truthy(base))
                .cloned()
                .unwrap_or_else(|| Value::from(""));
            let mut token = new_token(path, value);
            token.configure(php::get_array(config, "extensions").unwrap_or(&empty))?;
            token.conditions = conditions;
            token.is_default |= is_default;
            self.register_token(token);
        }
        Ok(())
    }

    /// `registerToken()`.
    fn register_token(&mut self, token: Token) -> usize {
        let place = self.tokens.len();
        self.by_name.insert(token.name.clone(), place);
        self.tokens.push(token);
        self.all_tokens.push(place);
        place
    }

    /// `addNegativeTokens()`.
    fn add_negative_tokens(&mut self) {
        for token in self.all_tokens.clone() {
            let token = &self.tokens[token];
            if token.category.as_deref() != Some("spacing")
                || matches!(&token.value, Value::String(value) if *value == "0rem")
            {
                continue;
            }
            let mut negative = token.copy();
            let (_, var_ref) = self.css_var(&token.path);
            negative.value = Value::from(format!(
                "calc({})",
                format!("{var_ref} * -1").replace("calc", "")
            ));
            negative.prop = format!("-{}", token.prop);
            negative.negated_path = Some(token.path.clone());
            if let Some(last) = negative.path.last_mut() {
                last.insert(0, '-');
            }
            negative.name = negative.path.join(".");
            self.register_token(negative);
        }
    }

    /// `transformValue()`: port of `TokenDictionary::execTransformOnToken()`
    /// for value transforms.
    fn transform_value(
        &mut self,
        token: usize,
        transform: &dyn Fn(&Self, &Value) -> Result<Value, Error>,
    ) -> Result<(), Error> {
        let value = transform(self, &self.tokens[token].value)?;
        let conditions = if self.tokens[token].is_conditional() {
            Some(values::map_conditions(
                &self.tokens[token].conditions,
                &|value| transform(self, value),
            )?)
        } else {
            None
        };
        let token = &mut self.tokens[token];
        token.value = value;
        if token.is_composite() {
            token.original_value = token.value.clone();
        }
        if let Some(conditions) = conditions {
            token.conditions = conditions;
        }
        Ok(())
    }

    /// `addCssVariable()`.
    fn add_css_variable(&mut self, token: usize) {
        let path = &self.tokens[token];
        let path: Vec<&str> = path
            .negated_path
            .as_ref()
            .unwrap_or(&path.path)
            .iter()
            .map(String::as_str)
            .filter(|part| !part.is_empty())
            .collect();
        let (var, var_ref) = self.css_var(&path);
        self.tokens[token].var = Some(var);
        self.tokens[token].var_ref = Some(var_ref);
    }

    /// `addConditionalTokens()`.
    fn add_conditional_tokens(&mut self) -> Result<(), Error> {
        for token in self.all_tokens.clone() {
            let token = &self.tokens[token];
            let Value::Array(conditions) = &token.conditions else {
                continue;
            };
            let mut leaves = Vec::new();
            values::walk(conditions, &mut Vec::new(), &|_| false, &mut leaves)?;
            let mut conditionals = Vec::new();
            for (mut path, value) in leaves {
                path.retain(|part| part != "base");
                if !path.is_empty() {
                    let mut conditional = token.copy();
                    conditional.value = value.clone();
                    conditional.condition = path.join(":");
                    conditionals.push(conditional);
                }
            }
            for conditional in conditionals {
                self.register_token(conditional);
            }
        }
        Ok(())
    }

    /// `addVirtualPalette()`.
    fn add_virtual_palette(&mut self) {
        let mut keys: IndexMap<String, Vec<String>> = IndexMap::new();
        for &token in &self.all_tokens {
            let token = &self.tokens[token];
            let Some(palette) = token.color_palette.as_ref().filter(|_| token.is_color()) else {
                continue;
            };
            for key_path in &palette.token_keys {
                keys.insert(key_path.join("."), key_path.clone());
            }
            for root in &palette.roots {
                if let Some(name) = default_palette_name(token, palette, root) {
                    keys.insert(name, Vec::new());
                }
            }
        }
        for segments in keys.into_values() {
            let path: Vec<String> = ["colors", "colorPalette"]
                .into_iter()
                .map(str::to_owned)
                .chain(segments)
                .collect();
            let mut parts = path
                .iter()
                .map(String::as_str)
                .filter(|part| !part.is_empty());
            let name = parts.clone().collect::<Vec<_>>().join(".");
            parts.next();
            let prop = parts.collect::<Vec<_>>().join(".");
            let mut token = Token::new(name.clone(), Value::from(name), path, prop);
            token.is_virtual = true;
            let token = self.register_token(token);
            self.add_css_variable(token);
        }
    }

    /// `processColorPalette()`.
    fn process_color_palette(&mut self, token: usize) {
        let token = &self.tokens[token];
        let Some(palette) = token.color_palette.as_ref().filter(|_| !token.is_virtual) else {
            return;
        };
        let var_of = |token: Option<&Token>| token.and_then(|token| token.var.clone());
        let reference_to =
            |token: &Token| token.var_ref.as_deref().map_or(Value::Null, Value::from);
        for root in &palette.roots {
            let colors = self.color_palettes.entry(root.join(".")).or_default();
            let path = replace_root_with_color_palette(&token.path, root);
            let find = |name: &str| self.by_name.get(name).map(|token| &self.tokens[*token]);
            let Some(var) = var_of(find(&path.join("."))) else {
                continue;
            };
            colors.insert(var, reference_to(token));
            if let Some(default_palette) = default_palette_name(token, palette, root)
                && let Some(var) = var_of(find("colors.colorPalette"))
                && let Some(named) = find(&token.path.join("."))
            {
                self.color_palettes
                    .entry(default_palette)
                    .or_default()
                    .insert(var, reference_to(named));
            }
        }
    }

    /// `processVars()`.
    fn process_vars(&mut self, token: usize) {
        let token = &self.tokens[token];
        if token.negated_path.is_some()
            || (!token.has_theme && token.is_virtual)
            || token.condition.is_empty()
        {
            return;
        }
        if let Some(var) = &token.var {
            self.vars
                .entry(token.condition.clone())
                .or_default()
                .insert(var.as_str(), token.value.clone());
        }
    }

    /// `processValue()`.
    fn process_value(&mut self, token: usize) -> Result<(), Error> {
        let token = &self.tokens[token];
        let Some(category) = token.category.as_ref().filter(|name| !name.is_empty()) else {
            return Ok(());
        };
        let value = if token.negated_path.is_none() {
            token.var_ref.clone().unwrap_or_default()
        } else if token.condition == "base" {
            js_value::to_string(&token.value)?
        } else {
            js_value::to_string(&token.original_value)?
        };
        self.values_by_category
            .entry(category.clone())
            .or_default()
            .insert(token.prop.clone(), value.clone());
        self.values.insert(token.name.clone(), value);
        Ok(())
    }

    /// `mix()`: port of `TokenDictionary::colorMix()`; the inner error is
    /// upstream's `invalid`, with its `value`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "an opacity is a small number, and JavaScript has floats only"
    )]
    fn mix<'a>(
        &self,
        value: &str,
        resolve_color: impl Fn(&str) -> Option<&'a str>,
    ) -> Result<Result<ColorMix, String>, Error> {
        let mut parts = value.split('/');
        let color = parts.next().unwrap_or_default();
        let opacity = parts.next().unwrap_or_default();
        if color.is_empty() || opacity.is_empty() {
            return Ok(Err(color.to_owned()));
        }
        let token = self
            .get_value(&format!("opacity.{opacity}"))
            .filter(|token| js_value::is_truthy(token));
        let percent = if let Some(token) = token {
            let number = match token {
                Value::String(text) => js_value::to_number(js_value::text(text.as_bytes())?),
                token => Some(token.clone()),
            };
            let percent = match number {
                Some(Value::Int(number)) => js_value::to_string(
                    &number
                        .checked_mul(100)
                        .map_or_else(|| Value::Float(number as f64 * 100.0), Value::Int),
                )?,
                Some(Value::Float(number)) => js_value::float_text(number * 100.0)?,
                _ => {
                    return Err(Error::InvalidArgument(format!(
                        "The \"opacity.{opacity}\" token is not a number."
                    )));
                }
            };
            percent + "%"
        } else if js_value::to_number(opacity).is_some() {
            format!("{opacity}%")
        } else {
            return Ok(Err(color.to_owned()));
        };
        let color = resolve_color(color).unwrap_or(color);
        Ok(Ok(ColorMix {
            value: format!("color-mix(in srgb, {color} {percent}, transparent)"),
            color: color.to_owned(),
        }))
    }

    /// `cssVar()`: port of `cssVar()` (packages/shared/src/css-var.ts): the
    /// variable, and the reference to it.
    fn css_var<T: AsRef<str>>(&self, path: &[T]) -> (String, String) {
        let mut var = "-".to_owned();
        if !self.prefix.is_empty() {
            var.push('-');
            push_dashed(&mut var, &self.prefix);
        }
        let mut name = String::new();
        for (index, part) in path.iter().enumerate() {
            if index > 0 {
                name.push('-');
            }
            for c in part.as_ref().chars() {
                if !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\u{81}'..)) {
                    name.push('\\');
                }
                name.push(c);
            }
        }
        if !name.is_empty() {
            var.push('-');
            push_dashed(&mut var, &name);
        }
        let var_ref = format!("var({var})");
        (var, var_ref)
    }
}

/// Appends `text`, with `-` and the lower case of each capital.
fn push_dashed(var: &mut String, text: &str) {
    for c in text.chars() {
        if c.is_ascii_uppercase() {
            var.push('-');
        }
        var.push(c.to_ascii_lowercase());
    }
}

/// A token of the config.
fn new_token(path: Vec<String>, value: Value) -> Token {
    let prop = path.get(1..).unwrap_or_default().join(".");
    Token::new(path.join("."), value, path, prop)
}

/// `filterDefault()`.
fn filter_default(mut path: Vec<String>) -> (Vec<String>, bool) {
    let is_default = path.iter().any(|part| part == "DEFAULT");
    if path.first().is_none_or(|part| part != "DEFAULT") {
        path.retain(|part| part != "DEFAULT");
    }
    (path, is_default)
}

/// `addColorPalette()`.
fn add_color_palette(token: &mut Token) {
    if !token.is_color() || token.is_virtual {
        return;
    }
    let names = token.path.get(1..).unwrap_or_default();
    let color_path = match names {
        [] => return,
        [name] => vec![name.clone()],
        [parents @ .., _] => parents.to_vec(),
    };
    let roots = (1..=color_path.len())
        .map(|length| color_path[..length].to_vec())
        .collect();
    let start = token
        .path
        .iter()
        .position(|part| *part == color_path[0])
        .map_or(0, |index| index + 1);
    let remaining = &token.path[start..];
    let mut token_keys: Vec<Vec<String>> = (0..remaining.len())
        .map(|index| remaining[index..].to_vec())
        .collect();
    if token_keys.is_empty() {
        token_keys.push(vec![String::new()]);
    }
    token.color_palette = Some(ColorPalette { roots, token_keys });
}

/// The name of the palette that a `DEFAULT` color gives to a root of one
/// segment.
fn default_palette_name(token: &Token, palette: &ColorPalette, root: &[String]) -> Option<String> {
    if !token.is_default || root.len() != 1 {
        return None;
    }
    let key_path: Vec<&str> = palette
        .token_keys
        .first()?
        .iter()
        .map(String::as_str)
        .filter(|part| !part.is_empty())
        .collect();
    (!key_path.is_empty()).then(|| format!("{}.{}", root[0], key_path.join(".")))
}

/// `replaceRootWithColorPalette()`.
fn replace_root_with_color_palette(path: &[String], root: &[String]) -> Vec<String> {
    let mut path = path.to_vec();
    if let Some(start) = path.windows(root.len()).position(|part| part == root) {
        path.splice(start..start + root.len(), ["colorPalette".to_owned()]);
    }
    path
}
