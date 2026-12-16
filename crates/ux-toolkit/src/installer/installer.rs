//! `Installer`: copies the files of a recipe (and of the recipes it
//! depends on) into a project, asking before it overwrites a changed file.
//!
//! Upstream: symfony/ux-toolkit src/Installer/Installer.php

use std::fmt;

use symfony_filesystem::Filesystem;
use symfony_filesystem::path::Path;

use crate::exception::{Error, Result};
use crate::installer::{InstallationReport, Pool, PoolResolver};
use crate::kit::Kit;
use crate::recipe::Recipe;
use crate::recipe::recipe::join;

/// `\Closure(string $question, string $existingFile, string $newFile): bool`:
/// whether to overwrite an existing file that differs from the recipe's.
pub type AskConfirmation<'a> = Box<dyn FnMut(&str, &str, &str) -> Result<bool> + 'a>;

/// `final class Installer`.
pub struct Installer<'a> {
    filesystem: Filesystem,
    ask_confirmation: AskConfirmation<'a>,
    pool_resolver: PoolResolver,
}

impl fmt::Debug for Installer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Installer")
            .field("filesystem", &self.filesystem)
            .finish_non_exhaustive()
    }
}

impl<'a> Installer<'a> {
    /// `new Installer($filesystem, $askConfirmation)`.
    pub fn new(filesystem: Filesystem, ask_confirmation: AskConfirmation<'a>) -> Self {
        Self {
            filesystem,
            ask_confirmation,
            pool_resolver: PoolResolver,
        }
    }

    /// `installRecipe($kit, $recipe, $destinationPath, $force)`.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` for a path that escapes its directory, the
    /// errors of the pool, of the filesystem and of the confirmation.
    pub fn install_recipe(
        &mut self,
        kit: &Kit,
        recipe: &Recipe,
        destination_path: &str,
        force: bool,
    ) -> Result<InstallationReport> {
        let pool = self.pool_resolver.resolve_for_recipe(kit, recipe)?;
        self.handle_pool(pool, destination_path, force)
    }

    fn handle_pool(
        &mut self,
        pool: Pool,
        destination_path: &str,
        force: bool,
    ) -> Result<InstallationReport> {
        let mut installed_files = Vec::new();

        for (recipe_absolute_path, files) in pool.get_files() {
            for (_, file) in files {
                let source_absolute_path_name =
                    join(&[recipe_absolute_path, &file.source_relative_path_name])?;
                let destination_absolute_path_name =
                    join(&[destination_path, &file.destination_relative_path_name])?;

                // Last-line defense: even though RecipeManifest and File already reject paths
                // escaping their directory, re-check the fully resolved paths right before the
                // filesystem read/write, so the copy can never land outside its base directory.
                if !is_base_path(recipe_absolute_path, &source_absolute_path_name)? {
                    return Err(Error::runtime(format!(
                        "Refusing to read \"{}\": source escapes the recipe directory.",
                        file.source_relative_path_name
                    )));
                }
                if !is_base_path(destination_path, &destination_absolute_path_name)? {
                    return Err(Error::runtime(format!(
                        "Refusing to write \"{}\": destination escapes the target directory.",
                        file.destination_relative_path_name
                    )));
                }

                if self.copy_file(
                    &source_absolute_path_name,
                    &destination_absolute_path_name,
                    force,
                )? {
                    installed_files.push(file.clone());
                }
            }
        }

        let (php, npm, importmap) = pool.into_dependencies();
        Ok(InstallationReport {
            new_files: installed_files,
            suggested_php_packages: php,
            suggested_npm_packages: npm,
            suggested_importmap_packages: importmap,
        })
    }

    fn copy_file(
        &mut self,
        source_absolute_path_name: &str,
        destination_absolute_path_name: &str,
        force: bool,
    ) -> Result<bool> {
        let exists = self
            .filesystem
            .exists(&[destination_absolute_path_name.as_bytes()])
            .map_err(|e| Error::filesystem(&e))?;
        if exists && !force {
            let existing = self
                .filesystem
                .read_file(destination_absolute_path_name.as_bytes())
                .map_err(|e| Error::filesystem(&e))?;
            let new = self
                .filesystem
                .read_file(source_absolute_path_name.as_bytes())
                .map_err(|e| Error::filesystem(&e))?;
            if existing == new {
                return Ok(true);
            }

            let question = format!(
                "File \"{destination_absolute_path_name}\" already exists. Do you want to overwrite it?"
            );
            if !(self.ask_confirmation)(
                &question,
                destination_absolute_path_name,
                source_absolute_path_name,
            )? {
                return Ok(false);
            }
        }

        self.filesystem
            .copy(
                source_absolute_path_name.as_bytes(),
                destination_absolute_path_name.as_bytes(),
                true,
            )
            .map_err(|e| Error::filesystem(&e))?;

        Ok(true)
    }
}

/// `Path::isBasePath($basePath, $ofPath)`: whether `of_path` is
/// `base_path` or inside it, both canonicalized. symfony-rs's
/// `symfony_filesystem::path::Path` does not have it yet; this follows
/// symfony/filesystem's documented behaviour.
fn is_base_path(base_path: &str, of_path: &str) -> Result<bool> {
    let base_path = Path::canonicalize(base_path.as_bytes()).map_err(|e| Error::filesystem(&e))?;
    let of_path = Path::canonicalize(of_path.as_bytes()).map_err(|e| Error::filesystem(&e))?;

    // Append slashes to prevent false positives
    let mut of_path = of_path;
    of_path.push(b'/');
    let mut base_path = base_path;
    while base_path.last() == Some(&b'/') {
        base_path.pop();
    }
    base_path.push(b'/');

    Ok(of_path.starts_with(&base_path))
}
