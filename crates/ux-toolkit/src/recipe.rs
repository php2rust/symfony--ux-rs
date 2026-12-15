//! `Symfony\UX\Toolkit\Recipe`: the recipes of a kit (components and
//! blocks) and how they are read from disk.
//!
//! Upstream: none

#[expect(clippy::module_inception, reason = "one module per upstream class")]
pub mod recipe;
pub mod recipe_manifest;
pub mod recipe_synchronizer;
pub mod recipe_type;

pub use recipe::{Example, Recipe};
pub use recipe_manifest::RecipeManifest;
pub use recipe_synchronizer::RecipeSynchronizer;
pub use recipe_type::RecipeType;
