//! Port of `Symfony\UX\StimulusBundle\Ux\UxPackageMetadata` (internal).
//!
//! Upstream: symfony/stimulus-bundle src/Ux/UxPackageMetadata.php

use std::path::PathBuf;

use php_value::PhpArray;

/// `UxPackageMetadata`.
#[derive(Debug, Clone, PartialEq)]
pub struct UxPackageMetadata {
    /// `$packageDirectory`: the directory of the package's `package.json`.
    pub package_directory: PathBuf,
    /// `$symfonyConfig`: the `symfony` key of the `package.json`.
    pub symfony_config: PhpArray,
    /// `$packageName`: the package name, without the `@`.
    pub package_name: String,
}
