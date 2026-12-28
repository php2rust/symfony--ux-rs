//! Port of `Symfony\UX\Css\Engine\TokenCss` (internal): Panda's
//! `generateTokenCss()`.
//!
//! It is in packages/generator/src/artifacts/css/token-css.ts, and gives
//! every token as a CSS variable, under the variable root, or under the selectors and
//! at-rules of the conditions of a semantic token.
//!
//! Panda nests the rules with postcss-nested; the same result is computed
//! here directly: at-rules wrap the rule, selectors are resolved against
//! their parent's `&`, and the variable root is removed from compound
//! selectors.
//!
//! Upstream: symfony/ux-css src/Engine/TokenCss.php

use indexmap::IndexSet;
use php_value::{PhpArray, Value};

use crate::engine::condition::ConditionType;
use crate::engine::condition_parser::{self, is_space, trim};
use crate::engine::conditions::Conditions;
use crate::engine::css::root::selectors;
use crate::engine::css::{NodeId, NodeKind, Root};
use crate::engine::js_value;
use crate::engine::tokens::Tokens;
use crate::exception::Error;
use crate::preg;

/// The default variable root.
pub const DEFAULT_ROOT: &str = ":where(:root, :host)";

/// `TokenCss`.
#[derive(Debug, Clone, Copy)]
pub struct TokenCss<'a> {
    tokens: &'a Tokens,
    conditions: &'a Conditions,
    root: &'a str,
}

impl<'a> TokenCss<'a> {
    /// `new TokenCss($tokens, $conditions, $root)`.
    #[must_use]
    pub const fn new(tokens: &'a Tokens, conditions: &'a Conditions, root: &'a str) -> Self {
        Self {
            tokens,
            conditions,
            root,
        }
    }

    /// `nodes()`: the content of the tokens layer.
    pub fn nodes(&self) -> Result<Root, Error> {
        let mut root = Root::new();
        for (condition, vars) in self.tokens.vars() {
            if vars.is_empty() {
                continue;
            }
            if condition == "base" {
                let rule = root.create_in(Root::ROOT, NodeKind::rule(self.root));
                append_declarations(&mut root, rule, vars)?;
            } else {
                self.append_conditional_rules(&mut root, condition, vars)?;
            }
        }
        Ok(root)
    }

    /// `conditionalRules()`: port of `stringifyVars()`.
    fn append_conditional_rules(
        &self,
        root: &mut Root,
        condition_key: &str,
        vars: &PhpArray,
    ) -> Result<(), Error> {
        let mut combinations: Vec<Vec<String>> = vec![Vec::new()];
        for key in condition_key.split(':') {
            let paths = match self.conditions.get(key) {
                Some(raw) => selector_paths(raw)?,
                None => Vec::new(),
            };
            combinations = combinations
                .iter()
                .flat_map(|partial| paths.iter().map(|path| [&**partial, &**path].concat()))
                .collect();
        }

        for segments in combinations {
            let mut container = Root::ROOT;
            let mut rule_selectors = vec![String::new()];
            for segment in &segments {
                if let Some(at_rule) = segment.strip_prefix('@') {
                    // `^@(\S+)\s*(.*)$`
                    let (name, params) =
                        at_rule.split_at(at_rule.find(is_space).unwrap_or(at_rule.len()));
                    let params = params.trim_start_matches(is_space);
                    container = root.create_in(container, NodeKind::at_rule(name, params));
                    rule_selectors = nest(&rule_selectors, &format!("{}&", self.root));
                } else if !segment.is_empty() {
                    rule_selectors = nest(&rule_selectors, &transform_segment(segment));
                }
            }
            let selector = self.without_root(rule_selectors.join(", "));
            let rule = root.create_in(container, NodeKind::rule(selector));
            append_declarations(root, rule, vars)?;
        }
        Ok(())
    }

    /// `withoutRoot()`: port of `cleanupSelectors()`: `:where(html).dark`
    /// becomes `.dark`.
    fn without_root(&self, selector: String) -> String {
        let parts = selectors(&selector);
        if parts.join(", ") == self.root || parts.join(",") == self.root {
            return selector;
        }
        let cleaned: Vec<String> = parts
            .iter()
            .map(|part| part.replace(self.root, ""))
            .filter(|part| !part.is_empty())
            .collect();
        if cleaned.is_empty() {
            selector
        } else {
            cleaned.join(", ")
        }
    }
}

/// `selectorPaths()`: port of `getSelectorPaths()`: a string gives one
/// path, a mixed condition its last part, a multi-block condition one path
/// per `@slot`.
fn selector_paths(condition: &Value) -> Result<Vec<Vec<String>>, Error> {
    match condition {
        Value::String(selector) => Ok(vec![vec![js_value::text(selector.as_bytes())?.to_owned()]]),
        Value::Array(list) if list.is_list() => match list.last() {
            Some((_, Value::String(part))) if !part.as_bytes().is_empty() => {
                Ok(vec![vec![js_value::text(part.as_bytes())?.to_owned()]])
            }
            _ => Ok(Vec::new()),
        },
        Value::Array(object) => {
            let mut paths = Vec::new();
            collect_slots(object, &mut Vec::new(), &mut paths)?;
            Ok(paths)
        }
        _ => Ok(Vec::new()),
    }
}

/// `$walk` of `selectorPaths()`.
fn collect_slots(
    node: &PhpArray,
    path: &mut Vec<String>,
    paths: &mut Vec<Vec<String>>,
) -> Result<(), Error> {
    for (key, value) in node {
        path.push(js_value::key_text(key)?.into_owned());
        match value {
            Value::String(slot) if *slot == "@slot" => paths.push(path.clone()),
            Value::Array(node) => collect_slots(node, path, paths)?,
            _ => {}
        }
        path.pop();
    }
    Ok(())
}

/// `transformSegment()`: port of `transformSegment()` and
/// `extractParentSelectors()` (packages/core/src/selector.ts): `.dark &`
/// becomes `&.dark`.
fn transform_segment(segment: &str) -> String {
    let mut parents = IndexSet::new();
    for selector in selectors(segment) {
        if condition_parser::parse_query(selector)
            .is_some_and(|condition| condition.kind == ConditionType::ParentNesting)
        {
            parents.insert(trim(&preg::replace(r"/\s&/", "", selector)).to_owned());
        }
    }
    match parents.as_slice() {
        slice if slice.is_empty() => segment.to_owned(),
        slice if slice.len() == 1 => format!("&{}", slice[0]),
        _ => {
            let parents: Vec<String> = parents.into_iter().collect();
            format!("&:where({})", parents.join(", "))
        }
    }
}

/// `nest()`: resolves a nested selector like postcss-nested: `&` stands for
/// the parent, a selector without `&` descends from it.
fn nest(parents: &[String], child: &str) -> Vec<String> {
    let children = selectors(child);
    parents
        .iter()
        .flat_map(|parent| {
            children.iter().map(move |selector| {
                if selector.contains('&') {
                    selector.replace('&', parent)
                } else if parent.is_empty() {
                    (*selector).to_owned()
                } else {
                    format!("{parent} {selector}")
                }
            })
        })
        .collect()
}

/// `declarations()`.
fn append_declarations(root: &mut Root, rule: NodeId, vars: &PhpArray) -> Result<(), Error> {
    for (name, value) in vars {
        let name = js_value::key_text(name)?;
        let value = js_value::to_string(value)?;
        root.create_in(rule, NodeKind::declaration(name, value, false));
    }
    Ok(())
}
