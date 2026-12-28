//! `Kit`: a kit and its recipes.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Kit.php

use std::sync::OnceLock;

use symfony_filesystem::path::Path;

use crate::exception::{Error, Result};
use crate::file::File;
use crate::kit::KitManifest;
use crate::recipe::{Recipe, RecipeType};

/// `final class Kit`.
#[derive(Debug, Clone)]
pub struct Kit {
    /// `$absolutePath`.
    pub absolute_path: String,
    /// `$manifest`.
    pub manifest: KitManifest,
    /// `$installAsMarkdown`: the kit's INSTALL.md.
    pub install_as_markdown: Option<String>,
    recipes: Vec<Recipe>,
    files: OnceLock<Vec<File>>,
}

impl PartialEq for Kit {
    fn eq(&self, other: &Self) -> bool {
        self.absolute_path == other.absolute_path
            && self.manifest == other.manifest
            && self.install_as_markdown == other.install_as_markdown
            && self.recipes == other.recipes
    }
}

impl Eq for Kit {}

impl Kit {
    /// `new Kit($absolutePath, $manifest)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when the path is not absolute.
    pub fn new(absolute_path: impl Into<String>, manifest: KitManifest) -> Result<Self> {
        let absolute_path = absolute_path.into();
        if !Path::is_absolute(absolute_path.as_bytes()) {
            return Err(Error::invalid_argument(format!(
                "Kit path \"{absolute_path}\" is not absolute."
            )));
        }
        Ok(Self {
            absolute_path,
            manifest,
            install_as_markdown: None,
            recipes: Vec::new(),
            files: OnceLock::new(),
        })
    }

    /// `getFiles()`: the kit-global files (e.g. fonts) to install with every
    /// recipe of the kit, read once from disk.
    ///
    /// # Errors
    ///
    /// The errors of [`File::collect`].
    pub fn get_files(&self) -> Result<&[File]> {
        if let Some(files) = self.files.get() {
            return Ok(files);
        }
        let files = File::collect(&self.absolute_path, &self.manifest.copy_files)?;
        Ok(self.files.get_or_init(|| files))
    }

    /// `addRecipe($recipe)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when a recipe of the same name is
    /// already registered.
    pub fn add_recipe(&mut self, recipe: Recipe) -> Result<()> {
        if self.recipes.iter().any(|r| r.name == recipe.name) {
            return Err(Error::invalid_argument(format!(
                "Recipe \"{}\" is already registered in the kit.",
                recipe.manifest.name
            )));
        }
        self.recipes.push(recipe);
        Ok(())
    }

    /// `getRecipes($type)`: the recipes, in the order they were added,
    /// of the given type only when one is given.
    pub fn get_recipes(&self, r#type: Option<RecipeType>) -> Vec<&Recipe> {
        self.recipes
            .iter()
            .filter(|recipe| r#type.is_none_or(|t| recipe.manifest.r#type == t))
            .collect()
    }

    /// `getRecipe($name, $type)`.
    pub fn get_recipe(&self, name: &str, r#type: Option<RecipeType>) -> Option<&Recipe> {
        self.recipes
            .iter()
            .find(|recipe| recipe.name == name)
            .filter(|recipe| r#type.is_none_or(|t| recipe.manifest.r#type == t))
    }
}
