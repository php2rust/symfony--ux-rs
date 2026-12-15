//! `InstallationReport`: what an installation wrote and what it suggests
//! to install.
//!
//! Upstream: symfony/ux-toolkit src/Installer/InstallationReport.php

use crate::dependency::{ImportmapPackageDependency, NpmPackageDependency, PhpPackageDependency};
use crate::file::File;

/// `final class InstallationReport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallationReport {
    /// `$newFiles`.
    pub new_files: Vec<File>,
    /// `$suggestedPhpPackages`, keyed by package name.
    pub suggested_php_packages: Vec<(String, PhpPackageDependency)>,
    /// `$suggestedNpmPackages`, keyed by package name.
    pub suggested_npm_packages: Vec<(String, NpmPackageDependency)>,
    /// `$suggestedImportmapPackages`, keyed by package.
    pub suggested_importmap_packages: Vec<(String, ImportmapPackageDependency)>,
}
