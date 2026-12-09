//! Port of `Symfony\UX\StimulusBundle\AssetMapper\MappedControllerAsset`
//! (internal).
//!
//! Upstream: symfony/stimulus-bundle src/AssetMapper/MappedControllerAsset.php

#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
)]
use std::sync::Arc;

use symfony_asset_mapper::MappedAsset;

use super::mapped_controller_auto_import::MappedControllerAutoImport;

/// `MappedControllerAsset`.
#[derive(Debug, Clone)]
#[expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
)]
pub struct MappedControllerAsset {
    /// `$asset`.
    pub asset: Arc<MappedAsset>,
    /// `$isLazy`.
    pub is_lazy: bool,
    /// `$autoImports`.
    pub auto_imports: Vec<MappedControllerAutoImport>,
}

impl MappedControllerAsset {
    /// `new MappedControllerAsset($asset, $isLazy, $autoImports)`.
    #[expect(
        clippy::disallowed_types,
        reason = "symfony-asset-mapper shares assets and services as Arc, as PHP shares objects"
    )]
    pub const fn new(
        asset: Arc<MappedAsset>,
        is_lazy: bool,
        auto_imports: Vec<MappedControllerAutoImport>,
    ) -> Self {
        Self {
            asset,
            is_lazy,
            auto_imports,
        }
    }
}
