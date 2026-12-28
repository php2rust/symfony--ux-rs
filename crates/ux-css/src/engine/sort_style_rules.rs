//! Port of `Symfony\UX\Css\Engine\SortStyleRules` (internal): Panda's
//! `sortStyleRules()` (packages/core/src/sort-style-rules.ts).
//!
//! Upstream: symfony/ux-css src/Engine/SortStyleRules.php

use std::cmp::Ordering;

use crate::engine::atomic_style::AtomicStyle;
use crate::engine::condition::{Condition, ConditionType};
use crate::engine::{at_rule_sorter, property_priority};
use crate::php::usort;

/// `PSEUDO_ORDER`.
const PSEUDO_ORDER: [&str; 7] = [
    ":link",
    ":visited",
    ":focus-within",
    ":focus",
    ":focus-visible",
    ":hover",
    ":active",
];

/// `sort()`.
#[must_use]
pub fn sort(styles: &[AtomicStyle]) -> Vec<&AtomicStyle> {
    let mut declarations = Vec::new();
    let mut with_selectors_only = Vec::new();
    let mut with_at_rules = Vec::new();
    for style in styles {
        let priority = property_priority::get(&style.entry.property);
        if style.conditions.is_empty() {
            declarations.push((priority, style));
        } else if has_at_rule(&style.conditions) {
            with_at_rules.push((flatten(&style.conditions), priority, style));
        } else {
            let score = style.conditions.first().map_or(0, pseudo_score);
            with_selectors_only.push(((style.conditions.len(), score, priority), style));
        }
    }
    declarations.sort_by_key(|(priority, _)| *priority);
    with_selectors_only.sort_by_key(|(key, _)| *key);

    let mut order: Vec<usize> = (0..with_at_rules.len()).collect();
    usort(&mut order, |a, b| {
        let (flattened_a, priority_a, _) = &with_at_rules[*a];
        let (flattened_b, priority_b, _) = &with_at_rules[*b];
        compare_flattened(flattened_a, flattened_b).then_with(|| priority_a.cmp(priority_b))
    });

    declarations
        .into_iter()
        .map(|(_, style)| style)
        .chain(with_selectors_only.into_iter().map(|(_, style)| style))
        .chain(order.into_iter().map(|index| with_at_rules[index].2))
        .collect()
}

/// `compareAtRuleOrMixed()`.
#[must_use]
pub fn compare_at_rule_or_mixed(a: &[Condition], b: &[Condition]) -> Ordering {
    compare_flattened(&flatten(a), &flatten(b))
}

/// `compareFlattened()`.
fn compare_flattened(a: &[&Condition], b: &[&Condition]) -> Ordering {
    for i in 0..a.len().max(b.len()) {
        let (condition_a, condition_b) = match (a.get(i), b.get(i)) {
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(a), Some(b)) => (*a, *b),
        };
        let order = if condition_a.is_at_rule() && condition_b.is_nesting() {
            Ordering::Greater
        } else if condition_a.is_nesting() && condition_b.is_at_rule() {
            Ordering::Less
        } else if condition_a.is_at_rule() && condition_b.is_at_rule() {
            match (at_rule(condition_a), at_rule(condition_b)) {
                ("", _) => Ordering::Less,
                (_, "") => Ordering::Greater,
                (a, b) => at_rule_sorter::compare(a, b),
            }
        } else if condition_a.is_nesting()
            && condition_b.is_nesting()
            && (i + 1 < a.len()) == (i + 1 < b.len())
        {
            pseudo_score(condition_a).cmp(&pseudo_score(condition_b))
        } else {
            Ordering::Equal
        };
        if order.is_ne() {
            return order;
        }
    }
    Ordering::Equal
}

/// The params of an at-rule, else the at-rule as written.
fn at_rule(condition: &Condition) -> &str {
    condition
        .params
        .as_deref()
        .or_else(|| condition.raw_text())
        .unwrap_or_default()
}

/// `hasAtRule()`.
fn has_at_rule(conditions: &[Condition]) -> bool {
    conditions.iter().any(|condition| {
        matches!(
            condition.kind,
            ConditionType::AtRule | ConditionType::Mixed | ConditionType::MultiBlock
        )
    })
}

/// `flatten()`.
fn flatten(conditions: &[Condition]) -> Vec<&Condition> {
    let mut flattened = Vec::new();
    for condition in conditions {
        match condition.kind {
            ConditionType::Mixed => flattened.extend(condition.parts()),
            ConditionType::MultiBlock => {
                flattened.extend(condition.parts().iter().flat_map(Condition::parts));
            }
            _ => flattened.push(condition),
        }
    }
    flattened
}

/// `pseudoScore()`.
fn pseudo_score(condition: &Condition) -> usize {
    let Some(selector) = condition.query() else {
        return 0;
    };
    PSEUDO_ORDER
        .iter()
        .position(|pseudo_class| selector.contains(pseudo_class))
        .map_or(0, |index| index + 1)
}
