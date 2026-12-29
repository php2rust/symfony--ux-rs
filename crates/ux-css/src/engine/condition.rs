//! Port of `Symfony\UX\Css\Engine\Condition` (internal): Panda's
//! `ConditionDetails`, an at-rule, a selector nesting, or a list of them.
//!
//! Upstream: symfony/ux-css src/Engine/Condition.php

use php_value::Value;

use crate::preg;

/// The `type` of a condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionType {
    /// `at-rule`.
    AtRule,
    /// `self-nesting`.
    SelfNesting,
    /// `parent-nesting`.
    ParentNesting,
    /// `combinator-nesting`.
    CombinatorNesting,
    /// `mixed`.
    Mixed,
    /// `multi-block`.
    MultiBlock,
}

/// The `value` of a condition.
#[derive(Debug, Clone, PartialEq)]
pub enum ConditionValue {
    /// The query.
    Query(String),
    /// The parts of a mixed or multi-block condition.
    Parts(Vec<Condition>),
}

/// `Condition`.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    /// `$type`.
    pub kind: ConditionType,
    /// `$value`.
    pub value: ConditionValue,
    /// `$raw`: the condition as the config writes it, a string or an array.
    pub raw: Value,
    /// `$name`.
    pub name: Option<String>,
    /// `$params`.
    pub params: Option<String>,
}

impl Condition {
    /// `new Condition($type, $value, $raw)`.
    #[must_use]
    pub const fn new(kind: ConditionType, value: ConditionValue, raw: Value) -> Self {
        Self {
            kind,
            value,
            raw,
            name: None,
            params: None,
        }
    }

    /// `new Condition(Condition::AT_RULE, $value, $raw, $name, $params)`.
    #[must_use]
    pub fn at_rule(value: &str, raw: &str, name: &str, params: String) -> Self {
        Self {
            kind: ConditionType::AtRule,
            value: ConditionValue::Query(value.to_owned()),
            raw: Value::from(raw),
            name: Some(name.to_owned()),
            params: Some(params),
        }
    }

    /// `$value` when it is a string.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        match &self.value {
            ConditionValue::Query(query) => Some(query),
            ConditionValue::Parts(_) => None,
        }
    }

    /// `$value` when it is a list.
    #[must_use]
    pub fn parts(&self) -> &[Self] {
        match &self.value {
            ConditionValue::Query(_) => &[],
            ConditionValue::Parts(parts) => parts,
        }
    }

    /// `$raw` when it is a string.
    #[must_use]
    pub fn raw_text(&self) -> Option<&str> {
        self.raw.as_string().and_then(|raw| raw.to_str())
    }

    /// `isAtRule()`.
    #[must_use]
    pub fn is_at_rule(&self) -> bool {
        self.kind == ConditionType::AtRule
    }

    /// `isNesting()`.
    #[must_use]
    pub const fn is_nesting(&self) -> bool {
        matches!(
            self.kind,
            ConditionType::SelfNesting
                | ConditionType::ParentNesting
                | ConditionType::CombinatorNesting
        )
    }

    /// `isPseudoElement()`.
    #[must_use]
    pub fn is_pseudo_element(&self) -> bool {
        self.raw_text()
            .is_some_and(|raw| preg::is_match(r"/::[\w-]/", raw))
    }
}
