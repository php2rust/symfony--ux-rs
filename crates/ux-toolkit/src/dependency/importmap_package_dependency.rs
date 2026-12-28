//! `ImportmapPackageDependency`: an importmap entry.
//!
//! Upstream: symfony/ux-toolkit src/Dependency/ImportmapPackageDependency.php

use std::fmt;

use crate::assert::Assert;
use crate::dependency::constraint_version::ConstraintVersion;
use crate::exception::Result;

/// `final class ImportmapPackageDependency`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportmapPackageDependency {
    /// `$package`.
    pub package: String,
    /// `$constraintVersion`.
    pub constraint_version: Option<ConstraintVersion>,
}

impl ImportmapPackageDependency {
    /// `new ImportmapPackageDependency($package, $constraintVersion)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when the name is not a valid
    /// importmap package name.
    pub fn new(
        package: impl Into<String>,
        constraint_version: Option<ConstraintVersion>,
    ) -> Result<Self> {
        let package = package.into();
        Assert::importmap_package_name(&package)?;
        Ok(Self {
            package,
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
        format!("Importmap package \"{self}\"")
    }
}

impl fmt::Display for ImportmapPackageDependency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.package)?;
        if let Some(version) = &self.constraint_version {
            write!(f, "@{version}")?;
        }
        Ok(())
    }
}
