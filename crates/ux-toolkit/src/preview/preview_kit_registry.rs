//! `PreviewKitRegistry`: the kits the "`ux_toolkit.preview.kits`" option
//! previews, by name, loaded on first use.
//!
//! Upstream: symfony/ux-toolkit src/Preview/PreviewKitRegistry.php

use std::fmt;
use std::sync::OnceLock;

use crate::exception::Result;
use crate::kit::{Kit, KitFactory};

/// `final class PreviewKitRegistry`.
pub struct PreviewKitRegistry {
    kit_factory: KitFactory,
    /// Kit name => absolute path of the kit directory, and the kit once
    /// loaded.
    kit_dirs: Vec<(String, String, OnceLock<Kit>)>,
}

impl fmt::Debug for PreviewKitRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreviewKitRegistry")
            .field(
                "kit_dirs",
                &self
                    .kit_dirs
                    .iter()
                    .map(|(name, dir, _)| (name, dir))
                    .collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

impl PreviewKitRegistry {
    /// `new PreviewKitRegistry($kitFactory, $kitDirs)`: `kit_dirs` maps a
    /// kit name to the absolute path of the kit directory.
    pub fn new(kit_factory: KitFactory, kit_dirs: Vec<(String, String)>) -> Self {
        Self {
            kit_factory,
            kit_dirs: kit_dirs
                .into_iter()
                .map(|(name, dir)| (name, dir, OnceLock::new()))
                .collect(),
        }
    }

    /// `getKits()`: every previewed kit, by name.
    ///
    /// # Errors
    ///
    /// The errors of `KitFactory::createKitFromAbsolutePath()`.
    pub fn get_kits(&self) -> Result<Vec<(&str, &Kit)>> {
        let mut kits = Vec::new();
        for (kit_name, _, _) in &self.kit_dirs {
            if let Some(kit) = self.get_kit(kit_name)? {
                kits.push((kit_name.as_str(), kit));
            }
        }
        Ok(kits)
    }

    /// `getKit($kitName)`, or `None` for a kit that is not previewed.
    ///
    /// # Errors
    ///
    /// The errors of `KitFactory::createKitFromAbsolutePath()`.
    pub fn get_kit(&self, kit_name: &str) -> Result<Option<&Kit>> {
        let Some((_, dir, kit)) = self.kit_dirs.iter().find(|(name, _, _)| name == kit_name) else {
            return Ok(None);
        };
        if kit.get().is_none() {
            let created = self.kit_factory.create_kit_from_absolute_path(dir)?;
            // Another thread may have set it first: its kit is the same.
            let _ = kit.set(created);
        }
        Ok(kit.get())
    }
}
