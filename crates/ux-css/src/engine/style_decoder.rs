//! Port of `Symfony\UX\Css\Engine\StyleDecoder` (internal): Panda's
//! `StyleDecoder::getAtomic()` (packages/core/src/style-decoder.ts).
//!
//! Upstream: symfony/ux-css src/Engine/StyleDecoder.php

use php_value::{Key, PhpArray, Value};

use crate::engine::atomic_style::AtomicStyle;
use crate::engine::condition::{Condition, ConditionType};
use crate::engine::conditions::{Conditions, compare_details};
use crate::engine::style_entry::StyleEntry;
use crate::engine::utilities::Utilities;
use crate::engine::{css_escaper, js_value, sort_style_rules};
use crate::exception::Error;
use crate::php;

/// `StyleDecoder`.
#[derive(Debug, Clone, Copy)]
pub struct StyleDecoder<'a> {
    utilities: &'a Utilities,
    conditions: &'a Conditions,
    prefix: &'a str,
}

/// What `transformEntry()` gives.
struct TransformedEntry {
    styles: PhpArray,
    important: bool,
    class_name: String,
}

impl<'a> StyleDecoder<'a> {
    /// `new StyleDecoder($utilities, $conditions, $prefix)`.
    #[must_use]
    pub const fn new(
        utilities: &'a Utilities,
        conditions: &'a Conditions,
        prefix: &'a str,
    ) -> Self {
        Self {
            utilities,
            conditions,
            prefix,
        }
    }

    /// `decode()`.
    pub fn decode(&self, entries: &[StyleEntry]) -> Result<Vec<AtomicStyle>, Error> {
        entries
            .iter()
            .map(|entry| self.decode_entry(entry))
            .collect()
    }

    /// `group()`: port of `StyleDecoder::getGroup()`: the entries as one
    /// style object, with no class selector around it.
    pub fn group(&self, entries: &[StyleEntry]) -> Result<PhpArray, Error> {
        let details = entries
            .iter()
            .map(|entry| {
                Ok(AtomicStyle {
                    entry: entry.clone(),
                    class_name: String::new(),
                    html_class: String::new(),
                    conditions: self.conditions.sort_details(&entry.conditions),
                    result: self.transform_entry(entry)?.styles,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;

        let mut group = PhpArray::new();
        for detail in sort_style_rules::sort(&details) {
            for block in expand_multi_block(&detail.conditions) {
                let path = self.condition_path(&block, Vec::new())?;
                deep_set(&mut group, &path, &detail.result);
            }
        }
        Ok(group)
    }

    /// `transformEntry()`.
    fn transform_entry(&self, entry: &StyleEntry) -> Result<TransformedEntry, Error> {
        let mut value = js_value::parse(&entry.value);
        let mut important = false;
        if matches!(value, Value::String(_)) {
            important = entry.value.contains('!');
            value = Value::from(js_value::trim(&js_value::remove_important(&entry.value)));
        }
        let transformed = self.utilities.transform(&entry.property, &value)?;
        Ok(TransformedEntry {
            styles: if important {
                mark_important(&transformed.styles)?
            } else {
                transformed.styles
            },
            important,
            class_name: transformed.class_name,
        })
    }

    /// `decodeEntry()`.
    fn decode_entry(&self, entry: &StyleEntry) -> Result<AtomicStyle, Error> {
        let transformed = self.transform_entry(entry)?;
        let mut html_class = String::new();
        for condition in self.conditions.finalize(&entry.conditions) {
            html_class.push_str(&condition);
            html_class.push(':');
        }
        if !self.prefix.is_empty() {
            html_class.push_str(self.prefix);
            html_class.push('-');
        }
        html_class.push_str(&transformed.class_name);

        let class_name = css_escaper::escape(&html_class);
        let mut selector = format!(".{class_name}");
        if transformed.important {
            selector.push_str("\\!");
            html_class.push('!');
        }

        let conditions = self.conditions.sort_details(&entry.conditions);
        let mut result = PhpArray::new();
        for block in expand_multi_block(&conditions) {
            let path = self.condition_path(&block, vec![selector.clone()])?;
            deep_set(&mut result, &path, &transformed.styles);
        }
        Ok(AtomicStyle {
            entry: entry.clone(),
            class_name,
            html_class,
            conditions,
            result,
        })
    }

    /// `conditionPath()` and `resolveCondition()`.
    fn condition_path(
        &self,
        conditions: &[&Condition],
        mut path: Vec<String>,
    ) -> Result<Vec<String>, Error> {
        for condition in conditions {
            match &condition.raw {
                _ if condition.kind == ConditionType::MultiBlock => {}
                Value::Array(raws) => {
                    for raw in raws.values() {
                        path.push(
                            self.utilities
                                .tokens
                                .resolve_references(&php::strval(raw)?)?,
                        );
                    }
                }
                raw => path.push(
                    self.utilities
                        .tokens
                        .resolve_references(&php::strval(raw)?)?,
                ),
            }
        }
        Ok(path)
    }
}

/// `expandMultiBlock()`.
fn expand_multi_block(conditions: &[Condition]) -> Vec<Vec<&Condition>> {
    if !conditions
        .iter()
        .any(|condition| condition.kind == ConditionType::MultiBlock)
    {
        return vec![conditions.iter().collect()];
    }
    let mut combinations: Vec<Vec<&Condition>> = vec![Vec::new()];
    for condition in conditions {
        let alternatives: Vec<Vec<&Condition>> = if condition.kind == ConditionType::MultiBlock {
            condition
                .parts()
                .iter()
                .map(|block| block.parts().iter().collect())
                .collect()
        } else {
            vec![vec![condition]]
        };
        combinations = combinations
            .iter()
            .flat_map(|partial| {
                alternatives
                    .iter()
                    .map(|choice| partial.iter().chain(choice).copied().collect())
            })
            .collect();
    }
    for combination in &mut combinations {
        combination.sort_by(|a, b| compare_details(a, b));
    }
    combinations
}

/// `deepSet()`.
fn deep_set(target: &mut PhpArray, path: &[String], value: &PhpArray) {
    let Some((key, rest)) = path.split_first() else {
        php::array_replace_recursive(target, value);
        return;
    };
    let key = Key::from(key.as_str());
    if !matches!(target.get(&key), Some(Value::Array(_))) {
        target.insert(key.clone(), Value::Array(PhpArray::new()));
    }
    if let Some(Value::Array(nested)) = target.get_mut(&key) {
        deep_set(nested, rest, value);
    }
}

/// `markImportant()`.
fn mark_important(styles: &PhpArray) -> Result<PhpArray, Error> {
    let mut marked = PhpArray::new();
    for (key, value) in styles {
        let value = match value {
            Value::String(_) | Value::Int(_) | Value::Float(_) => {
                Value::from(js_value::to_string(value)? + " !important")
            }
            Value::Array(nested) => Value::Array(mark_important(nested)?),
            value => value.clone(),
        };
        marked.insert(key.clone(), value);
    }
    Ok(marked)
}
