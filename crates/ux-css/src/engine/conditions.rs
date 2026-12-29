//! Port of `Symfony\UX\Css\Engine\Conditions` (internal): Panda's
//! `Conditions` (packages/core/src/conditions.ts), plus the runtime sort of
//! `styled-system/css/conditions.mjs`.
//!
//! Upstream: symfony/ux-css src/Engine/Conditions.php

use std::cmp::Ordering;
use std::iter;

use indexmap::IndexMap;
use php_value::{PhpArray, Value};

use crate::engine::breakpoints::Breakpoints;
use crate::engine::condition::{Condition, ConditionType};
use crate::engine::{condition_parser, js_value, units};
use crate::exception::Error;
use crate::php::ucfirst;

/// The container sizes and names, and the themes of a Panda config.
#[derive(Debug, Clone, Default)]
pub struct ConditionSources {
    /// `$containerSizes`.
    pub container_sizes: PhpArray,
    /// `$containerNames`.
    pub container_names: Vec<String>,
    /// `$themes`.
    pub themes: PhpArray,
}

/// `Conditions`.
#[derive(Debug, Clone)]
pub struct Conditions {
    /// `$breakpoints`.
    pub breakpoints: Breakpoints,
    values: IndexMap<String, Option<Condition>>,
}

impl Conditions {
    /// `new Conditions($conditions, $breakpoints, $containerSizes, $containerNames, $themes)`:
    /// `conditions` is the section of a Panda config.
    pub fn new(
        conditions: &PhpArray,
        breakpoints: Breakpoints,
        sources: &ConditionSources,
    ) -> Result<Self, Error> {
        let mut values = IndexMap::new();
        for (name, condition) in conditions {
            values.insert(
                format!("_{}", js_value::key_text(name)?),
                condition_parser::parse(condition)?,
            );
        }
        for (name, condition) in breakpoints.conditions()? {
            values.insert(name, Some(condition));
        }
        for container in iter::once("").chain(sources.container_names.iter().map(String::as_str)) {
            for (size, value) in &sources.container_sizes {
                let value = js_value::to_string(value)?;
                let rem = units::to_rem(&value)?;
                values.insert(
                    format!("@{container}/{}", js_value::key_text(size)?),
                    Some(Condition::at_rule(
                        &rem,
                        &format!("@container {container} (min-width: {rem})"),
                        "container",
                        format!("{container} {value}"),
                    )),
                );
            }
        }
        for theme in sources.themes.keys() {
            let theme = js_value::key_text(theme)?;
            values.insert(
                format!("_theme{}", ucfirst(&theme)),
                condition_parser::parse_query(&format!("[data-panda-theme={theme}] &")),
            );
        }
        Ok(Self {
            breakpoints,
            values,
        })
    }

    /// `getNames()`.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    /// `has()`.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    /// `isCondition()`.
    #[must_use]
    pub fn is_condition(&self, key: &str) -> bool {
        key == "base" || self.has(key) || key.starts_with('@') || key.contains('&')
    }

    /// `get()`: the condition as written in the config, a string or an
    /// array.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values
            .get(key)?
            .as_ref()
            .map(|condition| &condition.raw)
    }

    /// `getRaw()`.
    #[must_use]
    pub fn get_raw(&self, key: &str) -> Option<Condition> {
        self.values
            .get(key)
            .cloned()
            .flatten()
            .or_else(|| condition_parser::parse_query(key))
    }

    /// `finalize()`.
    #[must_use]
    pub fn finalize(&self, paths: &[String]) -> Vec<String> {
        paths
            .iter()
            .map(|path| {
                if path == "base" || self.has(path) {
                    path.strip_prefix('_').unwrap_or(path).to_owned()
                } else if path.contains(['&', '@']) {
                    arbitrary(path)
                } else {
                    path.clone()
                }
            })
            .collect()
    }

    /// `sortDetails()`: the build order: at-rules first, pseudo-elements
    /// last, source order otherwise.
    #[must_use]
    pub fn sort_details(&self, conditions: &[String]) -> Vec<Condition> {
        let mut flattened: Vec<Condition> = conditions
            .iter()
            .filter_map(|key| self.get_raw(key))
            .flat_map(|condition| {
                if condition.kind == ConditionType::Mixed {
                    condition.parts().to_vec()
                } else {
                    vec![condition]
                }
            })
            .collect();
        flattened.sort_by(compare_details);
        flattened
    }
}

/// An arbitrary selector or at-rule in a class name.
pub(crate) fn arbitrary(condition: &str) -> String {
    format!("[{}]", js_value::trim(condition).replace(' ', "_"))
}

/// The order of the build: at-rules first, pseudo-elements last; the sort
/// is stable, so equal conditions keep their place.
pub(crate) fn compare_details(a: &Condition, b: &Condition) -> Ordering {
    b.is_at_rule()
        .cmp(&a.is_at_rule())
        .then_with(|| a.is_pseudo_element().cmp(&b.is_pseudo_element()))
}
