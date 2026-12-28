//! Port of `Symfony\UX\Css\Engine\ConditionParser` (internal): Panda's
//! `parseCondition()` (packages/core/src/parse-condition.ts).
//!
//! Upstream: symfony/ux-css src/Engine/ConditionParser.php

use php_value::{PhpArray, Value};

use crate::engine::condition::{Condition, ConditionType, ConditionValue};
use crate::engine::js_value;
use crate::exception::Error;
use crate::php;

/// `parse()` of a query, a list of queries, or an object with `@slot`
/// leaves; `None` for another value.
pub fn parse(condition: &Value) -> Result<Option<Condition>, Error> {
    match condition {
        Value::String(query) => Ok(parse_query(js_value::text(query.as_bytes())?)),
        Value::Array(list) if list.is_list() => {
            let parts: Vec<Condition> = list
                .values()
                .filter_map(|part| parse(part).transpose())
                .collect::<Result<_, _>>()?;
            Ok(Some(Condition::new(
                ConditionType::Mixed,
                ConditionValue::Parts(parts),
                condition.clone(),
            )))
        }
        Value::Array(object) => parse_object(object),
        _ => Ok(None),
    }
}

/// `parse()` of a query.
#[must_use]
pub fn parse_query(condition: &str) -> Option<Condition> {
    if let Some(at_rule) = condition.strip_prefix('@') {
        // `^@([^\s(]*)\s*(.*)$`
        let (name, params) = split_at_rule(at_rule);
        let params = rtrim(params.trim_start_matches(is_space)).to_owned();
        return Some(Condition::at_rule(&params.clone(), condition, name, params));
    }
    let kind = if condition.starts_with('&') {
        ConditionType::SelfNesting
    } else if condition.ends_with(" &") {
        ConditionType::ParentNesting
    } else if condition.contains('&') {
        ConditionType::CombinatorNesting
    } else {
        return None;
    };
    Some(Condition::new(
        kind,
        ConditionValue::Query(condition.to_owned()),
        Value::from(condition),
    ))
}

/// PCRE's `\s`.
pub(crate) const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{0B}' | '\u{0C}')
}

/// The name of an at-rule (`[^\s(]*`) and what follows it.
pub(crate) fn split_at_rule(at_rule: &str) -> (&str, &str) {
    let end = at_rule
        .find(|c| is_space(c) || c == '(')
        .unwrap_or(at_rule.len());
    at_rule.split_at(end)
}

/// PHP's `rtrim()`.
pub(crate) fn rtrim(text: &str) -> &str {
    text.trim_end_matches([' ', '\n', '\r', '\t', '\u{0B}', '\0'])
}

/// PHP's `trim()`.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\n', '\r', '\t', '\u{0B}', '\0'])
}

/// `parseObject()`.
fn parse_object(object: &PhpArray) -> Result<Option<Condition>, Error> {
    let mut blocks = Vec::new();
    collect_blocks(object, &mut Vec::new(), &mut blocks)?;
    if blocks.len() < 2 {
        return Ok(blocks.pop());
    }
    Ok(Some(Condition::new(
        ConditionType::MultiBlock,
        ConditionValue::Parts(blocks),
        Value::Array(object.clone()),
    )))
}

/// `$traverse` of `parseObject()`: a mixed condition for each `@slot`.
fn collect_blocks(
    node: &PhpArray,
    path: &mut Vec<String>,
    blocks: &mut Vec<Condition>,
) -> Result<(), Error> {
    for (key, value) in node {
        path.push(js_value::key_text(key)?.into_owned());
        match value {
            Value::String(slot) if *slot == "@slot" => {
                let parsed = parse(&Value::Array(php::text_list(&*path)))?;
                blocks.extend(parsed.filter(|condition| !condition.parts().is_empty()));
            }
            Value::Array(node) => collect_blocks(node, path, blocks)?,
            _ => {}
        }
        path.pop();
    }
    Ok(())
}
