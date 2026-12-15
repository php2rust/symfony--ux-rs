//! Upstream: symfony/ux-toolkit tests/Kit/KitTest.php

use symfony_ux_toolkit::kit::{Kit, KitManifest};
use symfony_ux_toolkit::recipe::{Recipe, RecipeType};

use crate::support::{INVALID_ARGUMENT, assert_error, foo_manifest, recipe_manifest, test_dir};

fn recipe(name: &str, directory: &str, r#type: RecipeType, manifest_name: &str) -> Recipe {
    Recipe::new(
        name,
        format!("{}/{directory}", test_dir()),
        recipe_manifest(r#type, manifest_name),
        None,
    )
    .unwrap()
}

#[test]
fn testShouldFailIfKitNameIsInvalid() {
    assert_error(
        KitManifest::new("-foobar", "Description", "MIT", "https://example.com"),
        INVALID_ARGUMENT,
        "Invalid kit name \"-foobar\".",
    );
}

#[test]
fn testShouldFailIfKitPathIsNotAbsolute() {
    let path = format!("./{}", test_dir());
    assert_error(
        Kit::new(path.as_str(), foo_manifest()),
        INVALID_ARGUMENT,
        &format!("Kit path \"{path}\" is not absolute."),
    );
}

#[test]
fn testCanAddRecipesToTheKit() {
    let mut kit = Kit::new(test_dir(), foo_manifest()).unwrap();
    kit.add_recipe(recipe("alert", "alert", RecipeType::Component, "Alert"))
        .unwrap();
    kit.add_recipe(recipe("table", "table", RecipeType::Component, "Table"))
        .unwrap();
    kit.add_recipe(recipe("login", "Login", RecipeType::Block, "Login"))
        .unwrap();

    assert_eq!(kit.get_recipes(None).len(), 3);
    assert_eq!(kit.get_recipes(Some(RecipeType::Component)).len(), 2);
    assert_eq!(kit.get_recipes(Some(RecipeType::Block)).len(), 1);
}

#[test]
fn testShouldFailIfComponentIsAlreadyRegisteredInTheKit() {
    let mut kit = Kit::new(test_dir(), foo_manifest()).unwrap();
    kit.add_recipe(recipe("alert", "alert", RecipeType::Component, "Alert"))
        .unwrap();
    assert_error(
        kit.add_recipe(recipe("alert", "alert", RecipeType::Component, "Alert")),
        INVALID_ARGUMENT,
        "Recipe \"Alert\" is already registered in the kit.",
    );
}

#[test]
fn testCanGetRecipeByName() {
    let mut kit = Kit::new(test_dir(), foo_manifest()).unwrap();
    kit.add_recipe(recipe("alert", "Alert", RecipeType::Component, "Alert"))
        .unwrap();
    kit.add_recipe(recipe("table", "Table", RecipeType::Component, "Table"))
        .unwrap();

    assert_eq!(
        kit.get_recipe("table", None).unwrap().manifest.name,
        "Table"
    );
    assert_eq!(
        kit.get_recipe("alert", None).unwrap().manifest.name,
        "Alert"
    );
}

#[test]
fn testShouldReturnNullIfRecipeIsNotFound() {
    let kit = Kit::new(test_dir(), foo_manifest()).unwrap();

    assert!(kit.get_recipe("table", None).is_none());
}
