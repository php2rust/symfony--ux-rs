//! `RecipeSynchronizer`: reads a recipe from its `manifest.json` (and its
//! README.md) and adds it to a kit.
//!
//! Upstream: symfony/ux-toolkit src/Recipe/RecipeSynchronizer.php

use std::fs;

use symfony_finder::SplFileInfo;

use crate::exception::{Error, ErrorClass, Result};
use crate::kit::Kit;
use crate::recipe::recipe::join;
use crate::recipe::{Recipe, RecipeManifest};

/// `final class RecipeSynchronizer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RecipeSynchronizer;

impl RecipeSynchronizer {
    /// `synchronizeRecipe($kit, $manifestFile)`.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` for a manifest that cannot be parsed, and the
    /// errors of [`Kit::add_recipe`].
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn synchronize_recipe(self, kit: &mut Kit, manifest_file: &SplFileInfo) -> Result<()> {
        let pathname = String::from_utf8_lossy(manifest_file.get_pathname()).into_owned();
        let contents = manifest_file
            .get_contents()
            .map_err(|e| Error::runtime(e.message()))?;
        let manifest =
            RecipeManifest::from_json(&String::from_utf8_lossy(&contents)).map_err(|e| {
                if matches!(e.class(), ErrorClass::Json | ErrorClass::InvalidArgument) {
                    Error::runtime(format!(
                        "Unable to parse manifest file \"{pathname}\": \"{}\"",
                        e.message()
                    ))
                    .with_previous(e)
                } else {
                    e
                }
            })?;

        let path = String::from_utf8_lossy(manifest_file.get_path()).into_owned();
        let doc_file = join(&[&path, "README.md"])?;
        let doc = if fs::metadata(&doc_file).is_ok_and(|m| m.is_file()) {
            Some(fs::read_to_string(&doc_file).map_err(|e| Error::runtime(e.to_string()))?)
        } else {
            None
        };

        let name = path
            .trim_end_matches(['/', '\\'])
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_owned();
        kit.add_recipe(Recipe::new(name, path, manifest, doc)?)
    }
}
