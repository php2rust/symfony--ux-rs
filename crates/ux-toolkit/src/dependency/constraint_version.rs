//! `ConstraintVersion`: the version constraint of a package dependency.
//!
//! Upstream: symfony/ux-toolkit src/Dependency/ConstraintVersion.php

use std::fmt;

use crate::php::version_compare;

/// `final class ConstraintVersion`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintVersion {
    /// `$value`.
    pub value: String,
}

impl ConstraintVersion {
    /// `new ConstraintVersion($value)`.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
        }
    }

    /// `isHigherThan()`: `version_compare($this->value, $version->value,
    /// '>')`.
    pub fn is_higher_than(&self, version: &Self) -> bool {
        version_compare(self.value.as_bytes(), version.value.as_bytes()) == 1
    }
}

impl fmt::Display for ConstraintVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}
