//! Upstream: symfony/ux-toolkit tests/Recipe/RecipeTest.php

use symfony_ux_toolkit::File;
use symfony_ux_toolkit::recipe::{Recipe, RecipeManifest, RecipeType};

use crate::support::{INVALID_ARGUMENT, assert_error, kits_dir, recipe_manifest, test_dir};

fn copy_files(source: &str, destination: &str) -> Vec<(String, String)> {
    vec![(source.to_owned(), destination.to_owned())]
}

fn table_files(destination: &str) -> Vec<File> {
    [
        "Table.html.twig",
        "Table/Body.html.twig",
        "Table/Caption.html.twig",
        "Table/Cell.html.twig",
        "Table/Footer.html.twig",
        "Table/Head.html.twig",
        "Table/Header.html.twig",
        "Table/Row.html.twig",
    ]
    .iter()
    .map(|file| {
        File::new(
            format!("templates/components/{file}"),
            format!("{destination}/components/{file}"),
        )
        .unwrap()
    })
    .collect()
}

fn create_recipe_with_doc(doc: &str) -> Recipe {
    Recipe::new(
        "x",
        test_dir(),
        recipe_manifest(RecipeType::Component, "x"),
        Some(doc.to_owned()),
    )
    .unwrap()
}

fn example_ids(recipe: &Recipe) -> Vec<String> {
    recipe
        .get_examples()
        .into_iter()
        .map(|example| example.id)
        .collect()
}

#[test]
fn testShouldFailWhenPathIsNotAbsolute() {
    assert_error(
        Recipe::new(
            "test-recipe",
            "relative/path",
            recipe_manifest(RecipeType::Component, "Test Recipe"),
            None,
        ),
        INVALID_ARGUMENT,
        "Kit path \"relative/path\" is not absolute.",
    );
}

#[test]
fn testShouldFailWhenInvalidCopyFiles() {
    assert_error(
        RecipeManifest::new(
            RecipeType::Component,
            "Test Recipe",
            copy_files("templates/", "/"),
        ),
        INVALID_ARGUMENT,
        "Copy file destination \"/\" must be a relative path.",
    );
}

#[test]
fn testGetCopyFiles() {
    let recipe = Recipe::new(
        "test-recipe",
        format!("{}/shadcn/table", kits_dir()),
        RecipeManifest::new(
            RecipeType::Component,
            "Test Recipe",
            copy_files("templates/", "templates/"),
        )
        .unwrap(),
        None,
    )
    .unwrap();

    assert_eq!(recipe.get_files().unwrap(), table_files("templates"));
}

#[test]
fn testGetCopyFilesWithDifferentDestDir() {
    let recipe = Recipe::new(
        "test-recipe",
        format!("{}/shadcn/table", kits_dir()),
        RecipeManifest::new(
            RecipeType::Component,
            "Test Recipe",
            copy_files("templates/", "dest-templates/"),
        )
        .unwrap(),
        None,
    )
    .unwrap();

    assert_eq!(recipe.get_files().unwrap(), table_files("dest-templates"));
}

#[test]
fn testGetDescriptionReadsTheReadmeFirstParagraph() {
    let manifest = recipe_manifest(RecipeType::Component, "Alert");

    let with_readme = Recipe::new(
        "alert",
        test_dir(),
        manifest.clone(),
        Some("# Alert\n\nDisplays a callout for user attention.\n\n::: example Demo".to_owned()),
    )
    .unwrap();
    assert_eq!(
        with_readme.get_description().as_deref(),
        Some("Displays a callout for user attention.")
    );

    assert_eq!(
        Recipe::new("alert", test_dir(), manifest.clone(), None)
            .unwrap()
            .get_description(),
        None
    );
    assert_eq!(
        Recipe::new(
            "alert",
            test_dir(),
            manifest,
            Some("# Alert\n\n::: example Demo".to_owned())
        )
        .unwrap()
        .get_description(),
        None
    );
}

#[test]
fn testGetExamplesReturnsPreviewBlocksOnly() {
    let doc = [
        "# Avatar",
        "",
        "A description.",
        "",
        "```twig",
        "<twig:Avatar size=\"sm | md\" />",
        "```",
        "",
        "```twig {\"preview\":true, \"height\":\"150px\"}",
        "<twig:Avatar><twig:Avatar:Image src=\"x.png\" /></twig:Avatar>",
        "```",
    ]
    .join("\n");

    let recipe = Recipe::new(
        "avatar",
        test_dir(),
        recipe_manifest(RecipeType::Component, "avatar"),
        Some(doc),
    )
    .unwrap();

    let examples = recipe.get_examples();

    assert_eq!(examples.len(), 1);
    assert_eq!(examples[0].id, "default");
    assert_eq!(examples[0].language, "twig");
    assert_eq!(
        examples[0].code,
        "<twig:Avatar><twig:Avatar:Image src=\"x.png\" /></twig:Avatar>"
    );
    assert!(!examples[0].options.collapse_class);
}

#[test]
fn testGetExamplesIsEmptyWithoutDoc() {
    let recipe = Recipe::new(
        "x",
        test_dir(),
        recipe_manifest(RecipeType::Component, "x"),
        None,
    )
    .unwrap();
    assert_eq!(recipe.get_examples(), Vec::new());
}

#[test]
fn testGetExamplesNamesEachExampleAfterTheHeadingAboveIt() {
    let doc = [
        "# Alert Dialog",
        "",
        "A description.",
        "",
        "```twig {\"preview\":true}",
        "<twig:AlertDialog />",
        "```",
        "",
        "## Examples",
        "",
        "### Small with Media",
        "",
        "```twig {\"preview\":true}",
        "<twig:AlertDialog size=\"sm\" />",
        "```",
        "",
        "#### Delay duration",
        "",
        "```twig {\"preview\":true}",
        "<twig:AlertDialog delay=\"500\" />",
        "```",
    ]
    .join("\n");

    assert_eq!(
        example_ids(&create_recipe_with_doc(&doc)),
        ["default", "small-with-media", "delay-duration"]
    );
}

#[test]
fn testGetExamplesNamesAnExampleWithoutHeadingDefault() {
    let doc = ["```twig {\"preview\":true}", "<twig:Badge />", "```"].join("\n");

    assert_eq!(example_ids(&create_recipe_with_doc(&doc)), ["default"]);
}

#[test]
fn testGetExamplesKeepsIdsUniqueWithinARecipe() {
    let doc = [
        "### Sizes",
        "",
        "```twig {\"preview\":true}",
        "<twig:Badge size=\"sm\" />",
        "```",
        "",
        "```twig {\"preview\":true}",
        "<twig:Badge size=\"lg\" />",
        "```",
        "",
        "### Sizes 2",
        "",
        "```twig {\"preview\":true}",
        "<twig:Badge size=\"xl\" />",
        "```",
    ]
    .join("\n");

    assert_eq!(
        example_ids(&create_recipe_with_doc(&doc)),
        ["sizes", "sizes-2", "sizes-2-2"]
    );
}

#[test]
fn testGetExamplesIgnoresHeadingLikeLinesInsideCodeBlocks() {
    let doc = [
        "### Install",
        "",
        "```bash",
        "# Run this first",
        "composer require foo",
        "```",
        "",
        "```twig {\"preview\":true}",
        "<twig:Badge />",
        "```",
    ]
    .join("\n");

    assert_eq!(example_ids(&create_recipe_with_doc(&doc)), ["install"]);
}

#[test]
fn testGetExamplesFallsBackToDefaultWhenAHeadingHasNoSluggableCharacter() {
    let doc = [
        "### !!!",
        "",
        "```twig {\"preview\":true}",
        "<twig:Badge />",
        "```",
    ]
    .join("\n");

    assert_eq!(example_ids(&create_recipe_with_doc(&doc)), ["default"]);
}

#[test]
fn testShouldFailWhenTheNameContainsAControlCharacter() {
    assert_error(
        Recipe::new(
            "button\x1b[8m",
            test_dir(),
            recipe_manifest(RecipeType::Component, "Button"),
            None,
        ),
        INVALID_ARGUMENT,
        r#"Invalid recipe name "button\x1B[8m"."#,
    );
}
