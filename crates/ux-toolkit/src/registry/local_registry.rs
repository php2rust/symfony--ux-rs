//! `LocalRegistry`: the kits shipped with the Toolkit (its `kits/`
//! directory).
//!
//! Upstream: symfony/ux-toolkit src/Registry/LocalRegistry.php

use std::any::Any;
use std::fs;

use symfony_filesystem::Filesystem;
use symfony_filesystem::path::Path;
use symfony_finder::Finder;

use crate::exception::{Error, Result};
use crate::kit::{Kit, KitFactory};
use crate::recipe::recipe::join;
use crate::regex;
use crate::registry::RegistryInterface;

/// `LocalRegistry::$kitsDir`: `kits/` next to the crate's sources.
const KITS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/kits");

/// `final class LocalRegistry`.
#[derive(Debug, Clone, Default)]
pub struct LocalRegistry {
    kit_factory: KitFactory,
    filesystem: Filesystem,
}

impl LocalRegistry {
    /// `new LocalRegistry($kitFactory, $filesystem)`.
    pub const fn new(kit_factory: KitFactory, filesystem: Filesystem) -> Self {
        Self {
            kit_factory,
            filesystem,
        }
    }

    /// `LocalRegistry::supports($kitName)`.
    pub fn supports(kit_name: &str) -> bool {
        regex::is_match("/^[a-zA-Z0-9_-]+$/", kit_name)
    }

    /// `LocalRegistry::getKitsDir()`.
    ///
    /// # Errors
    ///
    /// The filesystem's exception when the path cannot be canonicalized.
    pub fn get_kits_dir() -> Result<String> {
        Path::canonicalize(KITS_DIR.as_bytes())
            .map(|path| String::from_utf8_lossy(&path).into_owned())
            .map_err(|e| Error::filesystem(&e))
    }

    /// `LocalRegistry::exists($kitName)`.
    pub fn exists(kit_name: &str) -> bool {
        Self::supports(kit_name)
            && join(&[KITS_DIR, kit_name])
                .is_ok_and(|dir| fs::metadata(dir).is_ok_and(|m| m.is_dir()))
    }

    /// `LocalRegistry::getAvailableKitsName()`.
    ///
    /// # Errors
    ///
    /// The finder's exception when the kits directory cannot be read.
    pub fn get_available_kits_name() -> Result<Vec<String>> {
        let mut finder = Finder::new();
        finder
            .directories()
            .r#in(KITS_DIR)
            .map_err(|e| Error::finder(&e))?
            .sort_by_name(false)
            .depth(0)
            .map_err(|e| Error::finder(&e))?;
        let mut names = Vec::new();
        for directory in finder.get_iterator().map_err(|e| Error::finder(&e))? {
            let directory = directory.map_err(|e| Error::finder(&e))?;
            let kit_name = String::from_utf8_lossy(directory.get_relative_pathname()).into_owned();
            if Self::supports(&kit_name) {
                names.push(kit_name);
            }
        }
        Ok(names)
    }

    /// `getAvailableKits()`: the available kits, loaded and keyed by name.
    ///
    /// # Errors
    ///
    /// The errors of [`Self::get_available_kits_name`] and of the kits.
    pub fn get_available_kits(&self) -> Result<Vec<(String, Kit)>> {
        Self::get_available_kits_name()?
            .into_iter()
            .map(|name| {
                let kit = self.get_kit(&name)?;
                Ok((name, kit))
            })
            .collect()
    }
}

impl RegistryInterface for LocalRegistry {
    fn get_kit(&self, kit_name: &str) -> Result<Kit> {
        let kit_dir = join(&[KITS_DIR, kit_name])?;
        if self
            .filesystem
            .exists(&[kit_dir.as_bytes()])
            .map_err(|e| Error::filesystem(&e))?
        {
            return self.kit_factory.create_kit_from_absolute_path(&kit_dir);
        }
        Err(Error::invalid_argument(format!(
            "Kit \"{kit_name}\" does not exist."
        )))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
