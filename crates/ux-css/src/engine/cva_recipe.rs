//! Port of `Symfony\UX\Css\Engine\CvaRecipe` (internal): Panda's `cva()`
//! resolution (packages/generator/src/artifacts/js/cva.ts).
//!
//! Upstream: symfony/ux-css src/Engine/CvaRecipe.php

use indexmap::IndexMap;
use php_value::numeric::var_export_float;
use php_value::serialize::serialize;
use php_value::{PhpArray, Value};
use twox_hash::XxHash3_128;

use crate::engine::class_name_generator::ClassNameGenerator;
use crate::engine::js_value;
use crate::exception::Error;
use crate::php;

/// `KEYS`.
const KEYS: [&str; 4] = ["base", "variants", "defaultVariants", "compoundVariants"];

/// The style hash of each value of each variant.
type Variants = IndexMap<String, IndexMap<String, PhpArray>>;

/// A compound variant.
#[derive(Debug, Clone)]
struct CompoundVariant {
    css: PhpArray,
    conditions: IndexMap<String, Vec<Value>>,
}

/// `CvaRecipe`.
#[derive(Debug, Clone)]
pub struct CvaRecipe {
    id: String,
    base: PhpArray,
    variants: Variants,
    default_variants: IndexMap<String, Value>,
    compound_variants: Vec<CompoundVariant>,
}

/// What `select()` gives.
struct Selection {
    applied: Vec<(String, String)>,
    compounds: Vec<usize>,
}

/// `new InvalidStyleException($message)`.
const fn invalid(message: String) -> Error {
    Error::InvalidStyle(message)
}

/// `implode('", "', array_keys($array))`.
fn names<T>(array: &IndexMap<String, T>) -> String {
    let names: Vec<&str> = array.keys().map(String::as_str).collect();
    names.join("\", \"")
}

/// `$config[$key] ?? []`, which must be an array.
fn section(config: &PhpArray, key: &str, expected: &str) -> Result<PhpArray, Error> {
    match php::get(config, key) {
        None => Ok(PhpArray::new()),
        Some(Value::Array(section)) => Ok(section.clone()),
        Some(section) => Err(invalid(format!(
            "The cva() \"{key}\" must be {expected}, got \"{}\".",
            section.debug_type()
        ))),
    }
}

impl CvaRecipe {
    /// `fromConfig()`.
    pub fn from_config(config: &PhpArray) -> Result<Self, Error> {
        for key in config.keys() {
            let key = js_value::key_text(key)?;
            if !KEYS.contains(&&*key) {
                return Err(invalid(format!(
                    "The cva() key \"{key}\" is not supported, supported keys are \"{}\".",
                    KEYS.join("\", \"")
                )));
            }
        }

        let base = match php::get(config, "base") {
            Some(base) => style_hash(base, "\"base\"")?,
            None => PhpArray::new(),
        };
        let variants = read_variants(config)?;

        let mut default_variants = IndexMap::new();
        for (name, value) in &section(config, "defaultVariants", "a hash")? {
            let name = js_value::key_text(name)?.into_owned();
            assert_declared_value(&variants, &name, value, "default variant")?;
            default_variants.insert(name, value.clone());
        }

        Ok(Self {
            id: format!(
                "{:032x}",
                XxHash3_128::oneshot(serialize(&Value::Array(config.clone())).as_bytes())
            ),
            base,
            compound_variants: read_compound_variants(config, &variants)?,
            variants,
            default_variants,
        })
    }

    /// `id()`.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// `styles()`.
    #[must_use]
    pub fn styles(&self) -> Vec<&PhpArray> {
        let mut styles = vec![&self.base];
        styles.extend(self.variants.values().flat_map(IndexMap::values));
        styles.extend(self.compound_variants.iter().map(|compound| &compound.css));
        styles
    }

    /// `key()`: props that resolve alike have the same key.
    pub fn key(&self, props: &PhpArray) -> Result<String, Error> {
        let selection = self.select(props)?;
        let applied = selection
            .applied
            .iter()
            .map(|(name, lookup)| Value::Array(php::text_list([name, lookup])));
        let compounds = selection
            .compounds
            .iter()
            .map(|index| Value::Int(i64::try_from(*index).unwrap_or(i64::MAX)));
        let key = PhpArray::list([
            Value::Array(PhpArray::list(applied)),
            Value::Array(PhpArray::list(compounds)),
        ]);
        Ok(php::json_encode_unescaped(&Value::Array(key)))
    }

    /// `resolve()`.
    pub fn resolve(
        &self,
        props: &PhpArray,
        generator: &ClassNameGenerator,
    ) -> Result<PhpArray, Error> {
        let selection = self.select(props)?;
        let mut css = self.base.clone();
        for (name, lookup) in &selection.applied {
            if let Some(hash) = self
                .variants
                .get(name)
                .and_then(|values| values.get(lookup))
            {
                css = generator.merge(&[&css, hash])?;
            }
        }
        let mut compound = PhpArray::new();
        for index in selection.compounds {
            compound = generator.merge(&[&compound, &self.compound_variants[index].css])?;
        }
        generator.merge(&[&css, &compound])
    }

    /// `combinations()`: `None` when there are more than `limit`.
    pub fn combinations(&self, limit: usize) -> Result<Option<Vec<PhpArray>>, Error> {
        let mut axes: IndexMap<&str, Vec<Value>> = IndexMap::new();
        let natural_values = |values: &IndexMap<String, PhpArray>| {
            values
                .keys()
                .map(|name| natural_value(name))
                .collect::<Result<Vec<_>, _>>()
        };
        for name in self.default_variants.keys() {
            if let Some(values) = self.variants.get(name) {
                axes.insert(name, natural_values(values)?);
            }
        }
        for (name, values) in &self.variants {
            if !self.default_variants.contains_key(name) {
                let mut values = natural_values(values)?;
                values.insert(0, Value::Null);
                axes.insert(name, values);
            }
        }

        let mut count = 1_usize;
        for values in axes.values() {
            count = count.saturating_mul(values.len());
            if count > limit {
                return Ok(None);
            }
        }

        let mut combinations = vec![PhpArray::new()];
        for (name, values) in axes {
            combinations = combinations
                .iter()
                .flat_map(|combination| {
                    values.iter().map(|value| {
                        let mut combination = combination.clone();
                        if !value.is_null() {
                            combination.insert(name, value.clone());
                        }
                        combination
                    })
                })
                .collect();
        }
        Ok(Some(combinations))
    }

    /// `undeclared()`.
    pub fn undeclared(&self, props: &PhpArray) -> Result<Option<String>, Error> {
        for (name, value) in props {
            if value.is_null() {
                continue;
            }
            let name = js_value::key_text(name)?;
            let Some(values) = self.variants.get(&*name) else {
                return Ok(Some(format!(
                    "The cva() variant \"{name}\" is not declared, declared variants are \"{}\".",
                    names(&self.variants)
                )));
            };
            if self.lookup(&name, value)?.is_none() {
                let printed = if value.is_scalar() {
                    print(value)?
                } else {
                    value.debug_type()
                };
                return Ok(Some(format!(
                    "The value \"{printed}\" of the cva() variant \"{name}\" is not declared, declared values are \"{}\".",
                    names(values)
                )));
            }
        }
        Ok(None)
    }

    /// `select()`.
    fn select(&self, props: &PhpArray) -> Result<Selection, Error> {
        let mut computed = self.default_variants.clone();
        for (name, value) in props {
            // Panda's compact() only drops undefined; Twig has none, so
            // null props fall back to the default
            if !value.is_null() {
                computed.insert(js_value::key_text(name)?.into_owned(), value.clone());
            }
        }

        let mut applied = Vec::new();
        for name in js_value::object_keys(computed.keys().cloned()) {
            if let Some(lookup) = self.lookup(&name, &computed[&name])? {
                applied.push((name, lookup));
            }
        }
        let compounds = self
            .compound_variants
            .iter()
            .enumerate()
            .filter(|(_, compound)| {
                compound.conditions.iter().all(|(name, values)| {
                    computed.get(name).is_some_and(|computed| {
                        values.iter().any(|value| js_strict_equals(computed, value))
                    })
                })
            })
            .map(|(index, _)| index)
            .collect();
        Ok(Selection { applied, compounds })
    }

    /// `lookup()`.
    fn lookup(&self, name: &str, value: &Value) -> Result<Option<String>, Error> {
        match self.variants.get(name) {
            Some(values) if value.is_scalar() => {
                Ok(printable(value)?.filter(|lookup| values.contains_key(lookup)))
            }
            _ => Ok(None),
        }
    }
}

/// The `variants` of a config.
fn read_variants(config: &PhpArray) -> Result<Variants, Error> {
    let mut variants = Variants::new();
    for (name, values) in &section(config, "variants", "a hash")? {
        let name = js_value::key_text(name)?.into_owned();
        let Value::Array(values) = values else {
            return Err(invalid(format!(
                "The cva() variant \"{name}\" must be a hash of values, got \"{}\".",
                values.debug_type()
            )));
        };
        let mut hashes = IndexMap::new();
        for (value_name, hash) in values {
            let value_name = js_value::key_text(value_name)?.into_owned();
            let hash = style_hash(hash, &format!("\"{name}.{value_name}\""))?;
            hashes.insert(value_name, hash);
        }
        variants.insert(name, hashes);
    }
    Ok(variants)
}

/// The `compoundVariants` of a config.
fn read_compound_variants(
    config: &PhpArray,
    variants: &Variants,
) -> Result<Vec<CompoundVariant>, Error> {
    let compounds = section(config, "compoundVariants", "a list of hashes")?;
    if !compounds.is_list() {
        return Err(invalid(
            "The cva() \"compoundVariants\" must be a list of hashes, got \"array\".".to_owned(),
        ));
    }
    let mut compound_variants = Vec::new();
    for (index, compound) in compounds.values().enumerate() {
        let compound = match compound {
            Value::Array(compound) if !php::is_filled_list(compound) => compound,
            compound => {
                return Err(invalid(format!(
                    "The cva() \"compoundVariants\" must be a list of hashes, item {index} is \"{}\".",
                    compound.debug_type()
                )));
            }
        };
        let Some(css) = compound.get(&"css".into()) else {
            return Err(invalid(format!(
                "The cva() compound variant {index} has no \"css\" key."
            )));
        };
        let mut conditions = IndexMap::new();
        for (name, value) in compound {
            let name = js_value::key_text(name)?.into_owned();
            if name == "css" {
                continue;
            }
            let values: Vec<Value> = match value {
                Value::Array(values) if values.is_list() => values.values().cloned().collect(),
                value => vec![value.clone()],
            };
            for value in &values {
                assert_declared_value(variants, &name, value, "compound variant")?;
            }
            conditions.insert(name, values);
        }
        let css = style_hash(css, &format!("\"css\" of the compound variant {index}"))?;
        compound_variants.push(CompoundVariant { css, conditions });
    }
    Ok(compound_variants)
}

/// `jsStrictEquals()`.
#[expect(
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "JavaScript compares every number as a float"
)]
fn js_strict_equals(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => *a as f64 == *b,
        (a, b) => a.is_scalar() && a.identical(b),
    }
}

/// `naturalValue()`.
fn natural_value(name: &str) -> Result<Value, Error> {
    match name {
        "true" => return Ok(Value::Bool(true)),
        "false" => return Ok(Value::Bool(false)),
        _ => {}
    }
    if let Some(number) = js_value::to_number(name)
        && printable(&number)?.as_deref() == Some(name)
    {
        return Ok(number);
    }
    Ok(Value::from(name))
}

/// `assertDeclaredValue()`.
fn assert_declared_value(
    variants: &Variants,
    name: &str,
    value: &Value,
    context: &str,
) -> Result<(), Error> {
    let Some(values) = variants.get(name) else {
        return Err(invalid(format!(
            "The cva() {context} \"{name}\" is not a declared variant, declared variants are \"{}\".",
            names(variants)
        )));
    };
    if !value.is_scalar() {
        return Err(invalid(format!(
            "The cva() {context} \"{name}\" must be a declared value, got \"{}\".",
            value.debug_type()
        )));
    }
    if printable(value)?.is_some_and(|lookup| values.contains_key(&lookup)) {
        return Ok(());
    }
    Err(invalid(format!(
        "The value \"{}\" of the cva() {context} \"{name}\" is not declared, declared values are \"{}\".",
        print(value)?,
        names(values)
    )))
}

/// `styleHash()`.
fn style_hash(value: &Value, label: &str) -> Result<PhpArray, Error> {
    match value {
        Value::Array(hash) if !php::is_filled_list(hash) => Ok(hash.clone()),
        value => Err(invalid(format!(
            "The cva() {label} must be a style hash, got \"{}\".",
            value.debug_type()
        ))),
    }
}

/// `JsValue::toString()`, `None` for a number that JavaScript does not
/// print as a style value.
fn printable(value: &Value) -> Result<Option<String>, Error> {
    match js_value::to_string(value) {
        Ok(text) => Ok(Some(text)),
        Err(Error::UnsupportedStyle(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `print()`.
fn print(value: &Value) -> Result<String, Error> {
    Ok(match (printable(value)?, value) {
        (Some(text), _) => text,
        (None, Value::Float(number)) => var_export_float(*number),
        (None, _) => String::new(),
    })
}
