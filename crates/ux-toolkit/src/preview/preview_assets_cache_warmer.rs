//! `PreviewAssetsCacheWarmer`: regenerates the preview files of every
//! previewed kit, so they exist before Tailwind and `AssetMapper` read
//! them.
//!
//! Upstream: symfony/ux-toolkit src/Preview/PreviewAssetsCacheWarmer.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry and the generator are shared services (Arc)"
)]

use std::fs;
use std::sync::Arc;

use symfony_filesystem::{Filesystem, Path};

use crate::exception::{Error, Result};
use crate::preview::{PreviewAssetsGenerator, PreviewKitRegistry};

/// `final class PreviewAssetsCacheWarmer implements CacheWarmerInterface`.
#[derive(Debug)]
pub struct PreviewAssetsCacheWarmer {
    kit_registry: Arc<PreviewKitRegistry>,
    generator: Arc<PreviewAssetsGenerator>,
    filesystem: Filesystem,
    output_dir: String,
}

impl PreviewAssetsCacheWarmer {
    /// `new PreviewAssetsCacheWarmer($kitRegistry, $generator,
    /// $filesystem, $outputDir)`.
    pub fn new(
        kit_registry: Arc<PreviewKitRegistry>,
        generator: Arc<PreviewAssetsGenerator>,
        filesystem: Filesystem,
        output_dir: impl Into<String>,
    ) -> Self {
        Self {
            kit_registry,
            generator,
            filesystem,
            output_dir: output_dir.into(),
        }
    }

    /// `isOptional()`.
    #[expect(
        clippy::unused_self,
        reason = "CacheWarmerInterface::isOptional() is an instance method"
    )]
    pub const fn is_optional(&self) -> bool {
        false
    }

    /// `warmUp($cacheDir, $buildDir)`: generates the files of every kit and
    /// removes the other files of the output directory.
    ///
    /// # Errors
    ///
    /// When a kit cannot be loaded, or a file cannot be written or
    /// removed.
    pub fn warm_up(&self, _cache_dir: &str, _build_dir: Option<&str>) -> Result<Vec<String>> {
        let mut files = Vec::new();
        for (kit_name, kit) in self.kit_registry.get_kits()? {
            files.extend(self.generator.generate(kit_name, kit, &self.output_dir)?);
        }

        // glob($outputDir.'/*'): sorted, without dot files.
        let mut previous_files: Vec<String> = fs::read_dir(&self.output_dir).map_or_else(
            |_| Vec::new(),
            |entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .filter(|name| !name.starts_with('.'))
                    .map(|name| format!("{}/{name}", self.output_dir))
                    .collect()
            },
        );
        previous_files.sort();

        let mut stale = Vec::new();
        for file in previous_files {
            let file = Path::canonicalize(file.as_bytes()).map_err(|e| Error::filesystem(&e))?;
            if !files.iter().any(|f| f.as_bytes() == file) {
                stale.push(file);
            }
        }
        let stale: Vec<&[u8]> = stale.iter().map(Vec::as_slice).collect();
        self.filesystem
            .remove(&stale)
            .map_err(|e| Error::filesystem(&e))?;

        Ok(Vec::new())
    }
}
