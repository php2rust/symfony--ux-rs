//! `KitFactory`: reads a kit from its directory.
//!
//! Upstream: symfony/ux-toolkit src/Kit/KitFactory.php

use std::fs;

use symfony_filesystem::Filesystem;
use symfony_filesystem::path::Path;

use crate::exception::{Error, ErrorClass, Result};
use crate::kit::{Kit, KitManifest, KitSynchronizer};
use crate::recipe::recipe::join;

/// `final class KitFactory`.
#[derive(Debug, Clone, Default)]
pub struct KitFactory {
    filesystem: Filesystem,
    kit_synchronizer: KitSynchronizer,
}

impl KitFactory {
    /// `new KitFactory($filesystem, $kitSynchronizer)`.
    pub const fn new(filesystem: Filesystem, kit_synchronizer: KitSynchronizer) -> Self {
        Self {
            filesystem,
            kit_synchronizer,
        }
    }

    /// `createKitFromAbsolutePath($absolutePath)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for a path that is not absolute, does
    /// not exist or has no manifest, a `\RuntimeException` for a manifest
    /// that is not JSON, and the errors of the manifest and the recipes.
    pub fn create_kit_from_absolute_path(&self, absolute_path: &str) -> Result<Kit> {
        if !Path::is_absolute(absolute_path.as_bytes()) {
            return Err(Error::invalid_argument(format!(
                "Path \"{absolute_path}\" is not absolute."
            )));
        }
        if !self.exists(absolute_path)? {
            return Err(Error::invalid_argument(format!(
                "Path \"{absolute_path}\" does not exist."
            )));
        }
        let manifest_path = join(&[absolute_path, "manifest.json"])?;
        if !self.exists(&manifest_path)? {
            return Err(Error::invalid_argument(format!(
                "File \"{manifest_path}\" not found."
            )));
        }

        let json = fs::read_to_string(&manifest_path).map_err(|e| Error::runtime(e.to_string()))?;
        let manifest = KitManifest::from_json(&json).map_err(|e| {
            if e.class() == ErrorClass::Json {
                Error::runtime(format!("Unable to parse \"{manifest_path}\"")).with_previous(e)
            } else {
                e
            }
        })?;

        let mut kit = Kit::new(absolute_path, manifest)?;
        self.kit_synchronizer.synchronize(&mut kit)?;
        Ok(kit)
    }

    fn exists(&self, path: &str) -> Result<bool> {
        self.filesystem
            .exists(&[path.as_bytes()])
            .map_err(|e| Error::runtime(e.to_string()))
    }
}
