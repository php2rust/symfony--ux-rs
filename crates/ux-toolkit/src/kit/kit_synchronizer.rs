//! `KitSynchronizer`: reads the INSTALL.md and the recipes of a kit from
//! disk.
//!
//! Upstream: symfony/ux-toolkit src/Kit/KitSynchronizer.php

use std::fs;
use std::result::Result as StdResult;

use symfony_filesystem::Filesystem;
use symfony_finder::Finder;

use crate::exception::{Error, Result};
use crate::kit::Kit;
use crate::recipe::RecipeSynchronizer;
use crate::recipe::recipe::join;

/// `final class KitSynchronizer`.
#[derive(Debug, Clone, Default)]
pub struct KitSynchronizer {
    filesystem: Filesystem,
    recipe_synchronizer: RecipeSynchronizer,
}

impl KitSynchronizer {
    /// `new KitSynchronizer($filesystem, $recipeSynchronizer)`.
    pub const fn new(filesystem: Filesystem, recipe_synchronizer: RecipeSynchronizer) -> Self {
        Self {
            filesystem,
            recipe_synchronizer,
        }
    }

    /// `synchronize($kit)`.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` when the kit has no recipe, and the errors of
    /// [`RecipeSynchronizer::synchronize_recipe`].
    pub fn synchronize(&self, kit: &mut Kit) -> Result<()> {
        let install_md = join(&[&kit.absolute_path, "INSTALL.md"])?;
        if self
            .filesystem
            .exists(&[install_md.as_bytes()])
            .map_err(|e| Error::runtime(e.to_string()))?
        {
            kit.install_as_markdown =
                Some(fs::read_to_string(&install_md).map_err(|e| Error::runtime(e.to_string()))?);
        }

        self.synchronize_recipes(kit)
    }

    fn synchronize_recipes(&self, kit: &mut Kit) -> Result<()> {
        let mut finder = Finder::new();
        finder
            .r#in(kit.absolute_path.as_str())
            .map_err(|e| Error::finder(&e))?
            .files()
            .depth("== 1")
            .map_err(|e| Error::finder(&e))?
            .sort_by_name(false)
            .name("manifest.json");

        let manifest_files = finder
            .get_iterator()
            .map_err(|e| Error::finder(&e))?
            .collect::<StdResult<Vec<_>, _>>()
            .map_err(|e| Error::finder(&e))?;
        if manifest_files.is_empty() {
            return Err(Error::runtime(format!(
                "No recipes found at \"{}\".",
                kit.absolute_path
            )));
        }

        for manifest_file in &manifest_files {
            self.recipe_synchronizer
                .synchronize_recipe(kit, manifest_file)?;
        }
        Ok(())
    }
}
