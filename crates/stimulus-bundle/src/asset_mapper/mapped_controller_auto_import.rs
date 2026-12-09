//! Port of `Symfony\UX\StimulusBundle\AssetMapper\MappedControllerAutoImport`
//! (internal).
//!
//! Upstream: symfony/stimulus-bundle src/AssetMapper/MappedControllerAutoImport.php

/// `MappedControllerAutoImport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedControllerAutoImport {
    /// `$path`: a source path, or the bare import name.
    pub path: Vec<u8>,
    /// `$isBareImport`.
    pub is_bare_import: bool,
}

impl MappedControllerAutoImport {
    /// `new MappedControllerAutoImport($path, $isBareImport)`.
    pub fn new(path: impl Into<Vec<u8>>, is_bare_import: bool) -> Self {
        Self {
            path: path.into(),
            is_bare_import,
        }
    }
}
