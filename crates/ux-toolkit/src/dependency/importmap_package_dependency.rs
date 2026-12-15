//! `ImportmapPackageDependency`: an importmap entry.
//!
//! Upstream: symfony/ux-toolkit src/Dependency/ImportmapPackageDependency.php

use std::fmt;

/// `final class ImportmapPackageDependency`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportmapPackageDependency {
    /// `$package`.
    pub package: String,
}

impl ImportmapPackageDependency {
    /// `new ImportmapPackageDependency($package)`.
    pub fn new(package: impl Into<String>) -> Self {
        Self {
            package: package.into(),
        }
    }

    /// `toDebug()`.
    pub fn to_debug(&self) -> String {
        format!("Importmap package \"{}\"", self.package)
    }
}

impl fmt::Display for ImportmapPackageDependency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.package)
    }
}
