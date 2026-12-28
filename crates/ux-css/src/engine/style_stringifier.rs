//! Port of `Symfony\UX\Css\Engine\StyleStringifier` (internal): Panda's
//! `stringify()` (packages/core/src/stringify.ts), building the tree
//! postcss would parse from its output.
//!
//! A block opens on the first declaration written inside it, and a nested
//! object closes the selector block around it, so declarations written
//! after a nested object land in a new rule, like in Panda.
//!
//! Upstream: symfony/ux-css src/Engine/StyleStringifier.php

use php_value::{PhpArray, Value};

use crate::engine::condition_parser::{is_space, rtrim, split_at_rule, trim};
use crate::engine::css::{NodeId, NodeKind, Root};
use crate::engine::{js_value, property_name, selectors, unitless};
use crate::exception::Error;
use crate::php;

/// The selectors around a style object, and the rule that is open for them.
#[derive(Debug)]
struct SelectorBlock {
    selectors: Vec<String>,
    rule: Option<NodeId>,
}

/// An at-rule around a style object, and its node once it is written.
#[derive(Debug)]
struct ConditionBlock {
    name: String,
    node: Option<NodeId>,
}

/// The tree being built, and the blocks around the current style object.
#[derive(Debug, Default)]
struct Stringifier {
    root: Root,
    selectors: Vec<SelectorBlock>,
    conditions: Vec<ConditionBlock>,
}

/// `stringify()`: a tree that holds the nodes.
pub fn stringify(style: &PhpArray) -> Result<Root, Error> {
    let mut stringifier = Stringifier::default();
    stringifier.parse(style)?;
    Ok(stringifier.root)
}

impl Stringifier {
    /// `parse()`: the innermost selectors are the last of `selectors`.
    fn parse(&mut self, style: &PhpArray) -> Result<(), Error> {
        for (name, value) in style {
            let name = js_value::key_text(name)?;
            match value {
                Value::Array(values) if name.starts_with('@') && php::is_filled_list(values) => {
                    for data in values.values() {
                        self.parse_value(&name, data)?;
                    }
                }
                value => self.parse_value(&name, value)?,
            }
        }
        Ok(())
    }

    /// A declaration, or a nested style object.
    fn parse_value(&mut self, name: &str, data: &Value) -> Result<(), Error> {
        let nested = match data {
            Value::Array(nested) if !php::is_filled_list(nested) => nested,
            _ => return self.write(name, data),
        };
        self.close_rule();
        if name.starts_with('@') {
            self.conditions.push(ConditionBlock {
                name: name.to_owned(),
                node: None,
            });
            self.parse(nested)?;
            self.conditions.pop();
            self.close_rule();
        } else {
            let mut resolved = selectors::parse(name);
            if let Some(parents) = self.selectors.last()
                && !parents.selectors.is_empty()
            {
                resolved = selectors::resolve(&parents.selectors, &resolved);
            }
            self.selectors.push(SelectorBlock {
                selectors: resolved,
                rule: None,
            });
            self.parse(nested)?;
            self.selectors.pop();
        }
        Ok(())
    }

    /// Closes the rule of the innermost selectors.
    fn close_rule(&mut self) {
        if let Some(block) = self.selectors.last_mut() {
            block.rule = None;
        }
    }

    /// `write()`.
    fn write(&mut self, name: &str, data: &Value) -> Result<(), Error> {
        if matches!(data, Value::Bool(false)) {
            return Ok(());
        }
        if name.starts_with('@') {
            return Err(Error::UnsupportedStyle(format!(
                "At-rule statements like \"{name}\" are not supported."
            )));
        }
        let container = self.open_blocks();

        let is_variable = name.starts_with("--");
        let value = match data {
            Value::Int(_) | Value::Float(_) => {
                let is_zero = matches!(data, Value::Int(0)) || matches!(data, Value::Float(0.0));
                let unit = if is_zero || is_variable || unitless::has(name) {
                    ""
                } else {
                    "px"
                };
                js_value::to_string(data)? + unit
            }
            Value::Array(items) => items
                .values()
                .map(|item| {
                    if item.is_scalar() {
                        js_value::to_string(item)
                    } else {
                        Ok(String::new())
                    }
                })
                .collect::<Result<Vec<_>, _>>()?
                .join(","),
            Value::Null => "null".to_owned(),
            data => js_value::to_string(data)?,
        };
        let (value, important) = split_important(&value);
        let property = if is_variable {
            name.to_owned()
        } else {
            property_name::to_css(name)
        };
        self.root.create_in(
            container,
            NodeKind::declaration(property, trim(value), important),
        );
        Ok(())
    }

    /// The node to write a declaration in, after the blocks around it are
    /// written.
    fn open_blocks(&mut self) -> NodeId {
        let mut container = Root::ROOT;
        for condition in &mut self.conditions {
            container = *condition.node.get_or_insert_with(|| {
                // `^@([^\s(]*)(\s*)(.*)$`
                let at_rule = condition.name.strip_prefix('@').unwrap_or_default();
                let (name, rest) = split_at_rule(at_rule);
                let params = rest.trim_start_matches(is_space);
                let spaces = &rest[..rest.len() - params.len()];
                self.root.create_in(
                    container,
                    NodeKind::AtRule {
                        name: name.to_owned(),
                        params: rtrim(params).to_owned(),
                        after_name: if spaces.is_empty() { " " } else { spaces }.to_owned(),
                    },
                )
            });
        }
        if let Some(block) = self.selectors.last_mut()
            && !block.selectors.is_empty()
        {
            container = *block.rule.get_or_insert_with(|| {
                let selectors: Vec<String> = block
                    .selectors
                    .iter()
                    .map(|selector| selector.replacen("& ", "", 1))
                    .collect();
                self.root
                    .create_in(container, NodeKind::rule(selectors.join(",")))
            });
        }
        container
    }
}

/// The value without a last `!important`, and whether it had one:
/// `/^(.*?)\s*!\s*important\s*$/is`.
fn split_important(value: &str) -> (&str, bool) {
    let important = || {
        let trimmed = value.trim_end_matches(is_space);
        let (before, word) = trimmed.split_at_checked(trimmed.len().checked_sub(9)?)?;
        word.eq_ignore_ascii_case("important")
            .then(|| before.trim_end_matches(is_space).strip_suffix('!'))
            .flatten()
    };
    important().map_or((value, false), |before| {
        (before.trim_end_matches(is_space), true)
    })
}
