//! `NpmPackageDependency`: an npm package, with an optional version constraint.
//!
//! Upstream: symfony/ux-toolkit src/Dependency/NpmPackageDependency.php

use std::fmt;

use crate::assert::Assert;
use crate::dependency::constraint_version::ConstraintVersion;
use crate::exception::Result;

/// `final class NpmPackageDependency`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpmPackageDependency {
    /// `$name`.
    pub name: String,
    /// `$constraintVersion`.
    pub constraint_version: Option<ConstraintVersion>,
}

impl NpmPackageDependency {
    /// `new NpmPackageDependency($name, $constraintVersion)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when the name is not a valid
    /// package name.
    pub fn new(
        name: impl Into<String>,
        constraint_version: Option<ConstraintVersion>,
    ) -> Result<Self> {
        let name = name.into();
        Assert::npm_package_name(&name)?;
        Ok(Self {
            name,
            constraint_version,
        })
    }

    /// `isHigherThan()`: false when either has no constraint.
    pub fn is_higher_than(&self, dependency: &Self) -> bool {
        match (&self.constraint_version, &dependency.constraint_version) {
            (Some(mine), Some(theirs)) => mine.is_higher_than(theirs),
            _ => false,
        }
    }

    /// `toDebug()`.
    pub fn to_debug(&self) -> String {
        format!("NPM package \"{self}\"")
    }
}

impl fmt::Display for NpmPackageDependency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)?;
        if let Some(version) = &self.constraint_version {
            write!(f, "@{version}")?;
        }
        Ok(())
    }
}
