//! Upstream: symfony/ux-toolkit tests/Recipe/RecipeSynchronizerTest.php

use symfony_finder::SplFileInfo;
use symfony_ux_toolkit::kit::Kit;
use symfony_ux_toolkit::recipe::{Recipe, RecipeSynchronizer};

use crate::support::{foo_manifest, kits_dir, test_dir};

#[test]
fn testSynchronize() {
    let mut kit = Kit::new(test_dir(), foo_manifest()).unwrap();
    let recipe_synchronizer = RecipeSynchronizer;

    assert_eq!(kit.get_recipes(None), Vec::<&Recipe>::new());

    recipe_synchronizer
        .synchronize_recipe(
            &mut kit,
            &SplFileInfo::new(
                format!("{}/shadcn/alert/manifest.json", kits_dir()),
                "alert",
                "alert/manifest.json",
            ),
        )
        .unwrap();

    let recipe_alert = kit.get_recipe("alert", None).unwrap();
    assert_eq!(recipe_alert.manifest.name, "Alert");
    // The alert recipe ships a README.md, loaded into the recipe.
    assert!(
        recipe_alert
            .doc
            .as_deref()
            .unwrap()
            .contains("::: installation")
    );
}
