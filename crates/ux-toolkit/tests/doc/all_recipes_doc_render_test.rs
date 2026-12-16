//! Port of tests/Doc/AllRecipesDocRenderTest.php: every recipe of every
//! local kit that has a doc (the data provider), rendered as Markdown.
//!
//! Upstream: symfony/ux-toolkit tests/Doc/AllRecipesDocRenderTest.php

use symfony_ux_toolkit::doc::RecipeDocRenderer;
use symfony_ux_toolkit::registry::local_registry::LocalRegistry;

use super::twig;
use crate::support::{load_kit_at, local_kit_path};

/// `provideDocumentedRecipes()`: `[$kitName, $recipeName]` of each recipe
/// with a doc.
fn provide_documented_recipes() -> Vec<(String, String)> {
    let mut cases = Vec::new();
    for kit_name in LocalRegistry::get_available_kits_name().unwrap() {
        let kit = load_kit_at(&local_kit_path(&kit_name));
        for recipe in kit.get_recipes(None) {
            if recipe.doc.is_some() {
                cases.push((kit_name.clone(), recipe.name.clone()));
            }
        }
    }
    cases
}

#[test]
fn testDocMdRenders() {
    let cases = provide_documented_recipes();
    assert_ne!(cases.len(), 0);
    for (kit_name, recipe_name) in cases {
        let kit = load_kit_at(&local_kit_path(&kit_name));
        let recipe = kit.get_recipe(&recipe_name, None).unwrap();

        let markdown = RecipeDocRenderer::new(twig(), None, None)
            .render_as_markdown(&kit, recipe)
            .unwrap();

        // Every directive was expanded: no unresolved `::: ...` line survives.
        assert!(
            !markdown.lines().any(|line| line.starts_with("::: ")),
            "{kit_name}/{recipe_name}: An unresolved directive is left in the rendered doc."
        );
        assert!(
            markdown.contains("## Installation"),
            "{kit_name}/{recipe_name}"
        );
        // A literal apostrophe leaking as `&#039;` means a field was Twig-escaped into the portable Markdown.
        assert!(
            !markdown.contains("&#039;"),
            "{kit_name}/{recipe_name}: An HTML entity leaked into the portable Markdown."
        );
    }
}
