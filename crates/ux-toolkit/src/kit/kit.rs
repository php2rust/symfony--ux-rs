//! `Kit`: a kit and its recipes.
//!
//! Upstream: symfony/ux-toolkit src/Kit/Kit.php

use symfony_filesystem::path::Path;

use crate::exception::{Error, Result};
use crate::kit::KitManifest;
use crate::recipe::{Recipe, RecipeType};

/// `final class Kit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kit {
    /// `$absolutePath`.
    pub absolute_path: String,
    /// `$manifest`.
    pub manifest: KitManifest,
    /// `$installAsMarkdown`: the kit's INSTALL.md.
    pub install_as_markdown: Option<String>,
    recipes: Vec<Recipe>,
}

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
        })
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
