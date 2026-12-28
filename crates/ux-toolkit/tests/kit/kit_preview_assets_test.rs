//! Upstream: symfony/ux-toolkit tests/Kit/KitPreviewAssetsTest.php

use std::fs;
use std::path::PathBuf;

use rstest::rstest;
use symfony_filesystem::{Filesystem, Path};
use symfony_finder::fs::realpath;
use symfony_ux_toolkit::kit::{KitFactory, KitSynchronizer};
use symfony_ux_toolkit::recipe::RecipeSynchronizer;
use symfony_ux_toolkit::registry::LocalRegistry;

use crate::support::local_kit_path;

/// `provideKitStylesheets()`: the kit.css of every local kit.
fn kit_stylesheets() -> Vec<String> {
    LocalRegistry::get_available_kits_name()
        .unwrap()
        .into_iter()
        .filter(|kit_name| {
            fs::metadata(format!("{}/kit.css", local_kit_path(kit_name))).is_ok_and(|m| m.is_file())
        })
        .collect()
}

#[rstest]
fn testKitStylesheetOnlyHoldsTheTheme(#[files("kits/*/kit.css")] kit_css: PathBuf) {
    let content = fs::read_to_string(kit_css).unwrap();

    assert!(!content.contains("@import"));
    // `assertDoesNotMatchRegularExpression('/@source(?!\s+not\s)/')`
    for (at, directive) in content.match_indices("@source") {
        let rest = &content[at + directive.len()..];
        assert!(
            rest.starts_with(char::is_whitespace)
                && rest
                    .trim_start()
                    .strip_prefix("not")
                    .is_some_and(|rest| rest.starts_with(char::is_whitespace)),
            "@source{rest}"
        );
    }
}

#[rstest]
fn testRecipeInstallsTheControllersItShips(
    #[files("kits/*/*/assets/controllers")]
    #[dirs]
    controllers_dir: PathBuf,
) {
    // On Windows rstest gives a `\\?\` path, which has no `/` and no root
    // for `Path`.
    let controllers_dir = realpath(controllers_dir.to_str().unwrap().as_bytes()).unwrap();
    let controllers_dir = PathBuf::from(String::from_utf8(controllers_dir).unwrap());
    let recipe_dir = controllers_dir.parent().unwrap().parent().unwrap();
    let kit_dir = recipe_dir.parent().unwrap();
    let recipe_name = recipe_dir.file_name().unwrap().to_str().unwrap();
    let kit = KitFactory::new(
        Filesystem::new(),
        KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
    )
    .create_kit_from_absolute_path(kit_dir.to_str().unwrap())
    .unwrap();
    let recipe = kit.get_recipe(recipe_name, None).unwrap();
    let installed_files: Vec<&str> = recipe
        .get_files()
        .unwrap()
        .iter()
        .map(|file| file.source_relative_path_name.as_str())
        .collect();

    for controller in fs::read_dir(&controllers_dir).unwrap() {
        let controller = controller.unwrap().path();
        if !controller.to_str().unwrap().ends_with("_controller.js") {
            continue;
        }
        let relative = Path::make_relative(
            controller.to_str().unwrap().as_bytes(),
            recipe.absolute_path.as_bytes(),
        )
        .unwrap();
        let relative = String::from_utf8(relative).unwrap();
        assert!(
            installed_files.contains(&relative.as_str()),
            "{relative} is not installed by {recipe_name}"
        );
    }
}

#[test]
fn testTailwindKitsShipAStylesheet() {
    assert_eq!(
        kit_stylesheets(),
        ["common", "daisyui-5", "flowbite-4", "flowbite-5", "shadcn"]
    );
}
