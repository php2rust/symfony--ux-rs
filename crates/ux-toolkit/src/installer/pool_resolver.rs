//! `PoolResolver`: the pool of a recipe, following its recipe
//! dependencies.
//!
//! Upstream: symfony/ux-toolkit src/Installer/PoolResolver.php

use std::ptr;

use crate::dependency::Dependency;
use crate::exception::{Error, Result};
use crate::installer::Pool;
use crate::kit::Kit;
use crate::recipe::Recipe;

/// `final class PoolResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PoolResolver;

impl PoolResolver {
    /// `resolveForRecipe($kit, $recipe)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` for a dependency on a recipe the kit does not
    /// have, and the errors of [`Kit::get_files`] and
    /// [`Recipe::get_files`].
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn resolve_for_recipe(self, kit: &Kit, recipe: &Recipe) -> Result<Pool> {
        let mut pool = Pool::new();

        for dependency in &kit.manifest.dependencies {
            add_package_dependency(&mut pool, dependency)?;
        }

        for file in kit.get_files()? {
            pool.add_file(&kit.absolute_path, file.clone());
        }

        // Process the component and its dependencies
        let mut recipes_stack = vec![recipe];
        let mut visited_recipes: Vec<&Recipe> = Vec::new();

        while let Some(current_recipe) = recipes_stack.pop() {
            // Skip circular references
            if visited_recipes.iter().any(|r| ptr::eq(*r, current_recipe)) {
                continue;
            }
            visited_recipes.push(current_recipe);

            for file in current_recipe.get_files()? {
                pool.add_file(&current_recipe.absolute_path, file.clone());
            }

            for dependency in &current_recipe.manifest.dependencies {
                if let Dependency::Recipe(recipe_dependency) = dependency {
                    let Some(dependency_recipe) = kit.get_recipe(&recipe_dependency.name, None)
                    else {
                        return Err(Error::logic(format!(
                            "The recipe \"{}\" has a dependency on unregistered recipe \"{}\".",
                            current_recipe.name, recipe_dependency.name
                        )));
                    };
                    recipes_stack.push(dependency_recipe);
                } else {
                    add_package_dependency(&mut pool, dependency)?;
                }
            }
        }

        Ok(pool)
    }
}

fn add_package_dependency(pool: &mut Pool, dependency: &Dependency) -> Result<()> {
    match dependency {
        Dependency::PhpPackage(dependency) => pool.add_php_package_dependency(dependency.clone()),
        Dependency::NpmPackage(dependency) => pool.add_npm_package_dependency(dependency.clone()),
        Dependency::ImportmapPackage(dependency) => {
            pool.add_importmap_package_dependency(dependency.clone());
        }
        Dependency::Recipe(_) => {
            return Err(Error::runtime(
                "Unknown package dependency type: \"Symfony\\UX\\Toolkit\\Dependency\\RecipeDependency\"",
            ));
        }
    }
    Ok(())
}
