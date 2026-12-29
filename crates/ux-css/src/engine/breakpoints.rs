//! Port of `Symfony\UX\Css\Engine\Breakpoints` (internal): Panda's
//! `Breakpoints` (packages/core/src/breakpoints.ts).
//!
//! Upstream: symfony/ux-css src/Engine/Breakpoints.php

use std::iter;

use indexmap::IndexMap;
use php_value::PhpArray;
use php_value::numeric::string_to_int;

use crate::engine::condition::Condition;
use crate::engine::{js_value, units};
use crate::exception::Error;
use crate::php::ucfirst;

/// The minimum and the maximum width of a breakpoint.
#[derive(Debug, Clone)]
struct Range {
    min: String,
    max: Option<String>,
}

/// `Breakpoints`.
#[derive(Debug, Clone)]
pub struct Breakpoints {
    /// `$keys`: `base`, then the names, smallest first.
    pub keys: Vec<String>,
    values: IndexMap<String, Range>,
}

impl Breakpoints {
    /// `new Breakpoints($breakpoints)`: the minimum widths, indexed by name.
    pub fn new(breakpoints: &PhpArray) -> Result<Self, Error> {
        let mut widths = breakpoints
            .iter()
            .map(|(name, width)| {
                Ok((
                    js_value::key_text(name)?.into_owned(),
                    js_value::to_string(width)?,
                ))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        widths.sort_by_key(|(_, width)| string_to_int(width.as_bytes()));

        let mut values = IndexMap::new();
        for (index, (name, width)) in widths.iter().enumerate() {
            let next = widths.get(index + 1);
            values.insert(
                name.clone(),
                Range {
                    min: units::to_rem(width)?,
                    max: next.map(|(_, next)| adjust(next)).transpose()?,
                },
            );
        }
        Ok(Self {
            keys: iter::once("base".to_owned())
                .chain(widths.into_iter().map(|(name, _)| name))
                .collect(),
            values,
        })
    }

    /// `getConditionNames()`.
    pub fn condition_names(&self) -> Result<Vec<String>, Error> {
        Ok(self.ranges()?.into_keys().collect())
    }

    /// `getConditions()`.
    pub fn conditions(&self) -> Result<IndexMap<String, Condition>, Error> {
        Ok(self
            .ranges()?
            .into_iter()
            .map(|(name, params)| {
                let raw = format!("@media {params}");
                let condition = Condition::at_rule(&name, &raw, "breakpoint", params);
                (name, condition)
            })
            .collect())
    }

    /// `getRanges()`: the media query params, indexed by condition name.
    fn ranges(&self) -> Result<IndexMap<String, String>, Error> {
        let mut ranges = IndexMap::new();
        for (name, range) in &self.values {
            let down = adjust(&range.min)?;
            ranges.insert(name.clone(), build(Some(&range.min), None));
            ranges.insert(
                format!("{name}Only"),
                build(Some(&range.min), range.max.as_deref()),
            );
            ranges.insert(format!("{name}Down"), build(None, Some(&down)));
        }
        for (index, (min, range)) in self.values.iter().enumerate() {
            for (max, next) in self.values.iter().skip(index + 1) {
                let max_width = adjust(&next.min)?;
                ranges.insert(
                    format!("{min}To{}", ucfirst(max)),
                    build(Some(&range.min), Some(&max_width)),
                );
            }
        }
        Ok(ranges)
    }
}

/// `build()`; one of the widths is always there.
fn build(min: Option<&str>, max: Option<&str>) -> String {
    let mut query = "screen".to_owned();
    if let Some(min) = min {
        query.extend([" and (min-width: ", min, ")"]);
    }
    if let Some(max) = max {
        query.extend([" and (max-width: ", max, ")"]);
    }
    query
}

/// `adjust()`: just under a width.
fn adjust(value: &str) -> Result<String, Error> {
    let width = units::parse_float(&units::to_px(value)?) - 0.04;
    units::to_rem(&(js_value::float_text(width)? + "px"))
}
