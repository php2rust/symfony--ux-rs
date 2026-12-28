//! `Installer`: copies the files of a recipe (and of the recipes it
//! depends on) into a project, asking before it overwrites a changed file.
//!
//! Upstream: symfony/ux-toolkit src/Installer/Installer.php

use std::{fmt, fs};

use php_value::path::{dirname_str, realpath};
use symfony_filesystem::Filesystem;
use symfony_filesystem::path::Path;

use crate::exception::{Error, Result};
use crate::file::File;
use crate::installer::{
    ComponentNameRewriter, InstallationDirectories, InstallationReport, Pool, PoolResolver,
    StimulusIdentifierRewriter,
};
use crate::kit::Kit;
use crate::recipe::Recipe;
use crate::recipe::recipe::join;

/// `\Closure(string $question, string $existingFile, string $newContents): bool`:
/// whether to overwrite an existing file that differs from the recipe's.
pub type AskConfirmation<'a> = Box<dyn FnMut(&str, &str, &[u8]) -> Result<bool> + 'a>;

/// A file to install, with its absolute source and destination.
struct FileCopy {
    installed_file: File,
    source_absolute_path_name: String,
    destination_absolute_path_name: String,
}

/// `final class Installer`.
pub struct Installer<'a> {
    filesystem: Filesystem,
    ask_confirmation: AskConfirmation<'a>,
    directories: InstallationDirectories,
    pool_resolver: PoolResolver,
}

impl fmt::Debug for Installer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Installer")
            .field("filesystem", &self.filesystem)
            .field("directories", &self.directories)
            .finish_non_exhaustive()
    }
}

impl<'a> Installer<'a> {
    /// `new Installer($filesystem, $askConfirmation, $directories)`.
    pub fn new(
        filesystem: Filesystem,
        ask_confirmation: AskConfirmation<'a>,
        directories: InstallationDirectories,
    ) -> Self {
        Self {
            filesystem,
            ask_confirmation,
            directories,
            pool_resolver: PoolResolver,
        }
    }

    /// `installRecipe($kit, $recipe, $destinationPath, $force)`.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` for a path that escapes its directory or that a
    /// symbolic link leads out of the target directory, the
    /// errors of the pool, of the filesystem and of the confirmation.
    pub fn install_recipe(
        &mut self,
        kit: &Kit,
        recipe: &Recipe,
        destination_path: &str,
        force: bool,
    ) -> Result<InstallationReport> {
        let pool = self.pool_resolver.resolve_for_recipe(kit, recipe)?;
        self.handle_pool(pool, kit, destination_path, force)
    }

    fn handle_pool(
        &mut self,
        pool: Pool,
        kit: &Kit,
        destination_path: &str,
        force: bool,
    ) -> Result<InstallationReport> {
        let copies = self.resolve_copies(&pool, destination_path)?;

        let mut installed_files = Vec::new();
        let component_name_rewriter =
            ComponentNameRewriter::for_kit(kit, &self.directories.get_component_name_prefix())?;
        let stimulus_identifier_rewriter = StimulusIdentifierRewriter::for_kit(
            kit,
            &self.directories.get_stimulus_identifier_prefix(),
        )?;

        for copy in copies {
            let source = &copy.source_absolute_path_name;
            let mut contents = self
                .filesystem
                .read_file(source.as_bytes())
                .map_err(|e| Error::filesystem(&e))?;
            if has_extension(source, ".twig") {
                contents = rewrite(contents, |contents| {
                    stimulus_identifier_rewriter.rewrite(&component_name_rewriter.rewrite(contents))
                });
            } else if has_extension(source, ".js") {
                contents = rewrite(contents, |contents| {
                    stimulus_identifier_rewriter.rewrite(contents)
                });
            }

            if self.write_file(&contents, &copy.destination_absolute_path_name, force)? {
                installed_files.push(copy.installed_file);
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

    /// Resolves and checks the paths of every file of the pool.
    fn resolve_copies(&self, pool: &Pool, destination_path: &str) -> Result<Vec<FileCopy>> {
        let mut copies = Vec::new();
        for (source_absolute_path, files) in pool.get_files() {
            for (_, file) in files {
                let installed_file = File::new(
                    file.source_relative_path_name.as_str(),
                    self.directories
                        .resolve(&file.destination_relative_path_name)?,
                )?;
                let source_absolute_path_name = join(&[
                    source_absolute_path,
                    &installed_file.source_relative_path_name,
                ])?;
                let destination_absolute_path_name = join(&[
                    destination_path,
                    &installed_file.destination_relative_path_name,
                ])?;

                // Last-line defense: even though the manifests and File already reject paths
                // escaping their directory, re-check the fully resolved paths of every file
                // before the first filesystem read/write, so that a refused file leaves the project untouched.
                if !is_base_path(source_absolute_path, &source_absolute_path_name)? {
                    return Err(Error::runtime(format!(
                        "Refusing to read \"{}\": source escapes the kit or recipe directory.",
                        installed_file.source_relative_path_name
                    )));
                }
                if !is_base_path(destination_path, &destination_absolute_path_name)? {
                    return Err(Error::runtime(format!(
                        "Refusing to write \"{}\": destination escapes the target directory.",
                        installed_file.destination_relative_path_name
                    )));
                }
                if !is_written_inside(destination_path, &destination_absolute_path_name)? {
                    return Err(Error::runtime(format!(
                        "Refusing to write \"{}\": a symbolic link leads it out of the target directory.",
                        installed_file.destination_relative_path_name
                    )));
                }

                copies.push(FileCopy {
                    installed_file,
                    source_absolute_path_name,
                    destination_absolute_path_name,
                });
            }
        }
        Ok(copies)
    }

    fn write_file(
        &mut self,
        contents: &[u8],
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
            if existing == contents {
                return Ok(true);
            }

            let question = format!(
                "File \"{destination_absolute_path_name}\" already exists. Do you want to overwrite it?"
            );
            if !(self.ask_confirmation)(&question, destination_absolute_path_name, contents)? {
                return Ok(false);
            }
        }

        self.filesystem
            .dump_file(destination_absolute_path_name.as_bytes(), contents)
            .map_err(|e| Error::filesystem(&e))?;

        Ok(true)
    }
}

/// `str_ends_with($path, $extension)`.
fn has_extension(path: &str, extension: &str) -> bool {
    path.ends_with(extension)
}

/// The contents a rewriter gives for a text file; a file that is not UTF-8
/// stays as it is.
fn rewrite(contents: Vec<u8>, rewriter: impl Fn(&str) -> String) -> Vec<u8> {
    if let Ok(text) = str::from_utf8(&contents) {
        return rewriter(text).into_bytes();
    }
    contents
}

/// `Path::isBasePath($basePath, $ofPath)`.
fn is_base_path(base_path: &str, of_path: &str) -> Result<bool> {
    Path::is_base_path(base_path.as_bytes(), of_path.as_bytes()).map_err(|e| Error::filesystem(&e))
}

/// `isWrittenInside($directory, $path)`: `Path::isBasePath()` compares
/// strings, while writing a file follows the symbolic links on its path.
fn is_written_inside(directory: &str, path: &str) -> Result<bool> {
    let directory = Path::canonicalize(directory.as_bytes()).map_err(|e| Error::filesystem(&e))?;
    let Some(real_directory) = realpath(&directory) else {
        // The directory does not exist yet, so no link can lead out of it
        return Ok(true);
    };

    let mut path = path.to_owned();
    while fs::symlink_metadata(&path).is_err() {
        path = dirname_str(&path);
    }

    // realpath() fails on a dangling link, whose target the write would create
    let Some(real_path) = realpath(path.as_bytes()) else {
        return Ok(false);
    };
    Path::is_base_path(&real_directory, &real_path).map_err(|e| Error::filesystem(&e))
}
