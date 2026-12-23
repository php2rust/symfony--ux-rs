//! Upstream: symfony/ux-toolkit tests/Installer/InstallerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the confirmation closure shares the list of asked files with the test (PHP's `use (&$askedFiles)`)"
)]

use std::cell::RefCell;
use std::fs;
use std::path::Path as StdPath;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use symfony_filesystem::{Filesystem, Path};
use symfony_ux_toolkit::Error;
use symfony_ux_toolkit::installer::{AskConfirmation, Installer};
use symfony_ux_toolkit::kit::{Kit, KitFactory, KitSynchronizer};
use symfony_ux_toolkit::recipe::RecipeSynchronizer;
use tempfile::TempDir;

use crate::support::local_kit_path;

/// `$this->tmpDir`: a new empty directory.
fn tmp_dir() -> TempDir {
    tempfile::Builder::new()
        .prefix("ux_toolkit_test_")
        .tempdir()
        .unwrap()
}

/// The `ux_toolkit.kit.kit_factory` service.
fn create_kit(kit_name: &str) -> Kit {
    KitFactory::new(
        Filesystem::new(),
        KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
    )
    .create_kit_from_absolute_path(&local_kit_path(kit_name))
    .unwrap()
}

/// `static fn () => throw new \BadFunctionCallException($message)`.
fn never_ask(message: &'static str) -> AskConfirmation<'static> {
    Box::new(move |_, _, _| Err(Error::logic(message)))
}

/// `Path::join($path, $name)`.
fn join(path: &str, name: &str) -> String {
    String::from_utf8(Path::join(&[path.as_bytes(), name.as_bytes()]).unwrap()).unwrap()
}

fn read(path: impl AsRef<StdPath>) -> Vec<u8> {
    fs::read(path).unwrap()
}

#[test]
fn testCanInstallComponent() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let mut installer = Installer::new(
        Filesystem::new(),
        never_ask("The installer should not ask for confirmation since the file does not exist."),
    );
    let kit = create_kit("shadcn");

    assert!(!StdPath::new(&format!("{tmp_dir}/Button.html.twig")).exists());

    let recipe = kit.get_recipe("button", None).unwrap();

    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    let target_file = format!("{tmp_dir}/templates/components/Button.html.twig");
    assert!(StdPath::new(&target_file).exists());
    assert_eq!(
        read(&target_file),
        read(format!(
            "{}/templates/components/Button.html.twig",
            recipe.absolute_path
        ))
    );
}

#[test]
fn testShouldAskIfFileAlreadyExists() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let asked_files = Rc::new(RefCell::new(Vec::<(String, String)>::new()));
    let asked = Rc::clone(&asked_files);
    let mut installer = Installer::new(
        Filesystem::new(),
        Box::new(move |_question, existing_file, new_file| {
            asked
                .borrow_mut()
                .push((existing_file.to_owned(), new_file.to_owned()));
            Ok(true)
        }),
    );
    let kit = create_kit("shadcn");
    let recipe = kit.get_recipe("button", None).unwrap();

    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    assert_eq!(*asked_files.borrow(), []);
    let target_file = format!("{tmp_dir}/templates/components/Button.html.twig");
    assert!(StdPath::new(&target_file).exists());
    assert_eq!(
        read(&target_file),
        read(format!(
            "{}/templates/components/Button.html.twig",
            recipe.absolute_path
        ))
    );

    Filesystem::new()
        .dump_file(target_file.as_bytes(), b"Local changes")
        .unwrap();
    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    let expected_existing_file = join(tmp_dir, "templates/components/Button.html.twig");
    let expected_new_file = join(
        &recipe.absolute_path,
        "templates/components/Button.html.twig",
    );
    assert_eq!(
        *asked_files.borrow(),
        [(expected_existing_file, expected_new_file)]
    );
}

#[test]
fn testShouldNotAskIfFileIsIdentical() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let mut installer = Installer::new(
        Filesystem::new(),
        never_ask("The installer should not ask for confirmation since the file is identical."),
    );
    let kit = create_kit("shadcn");
    let recipe = kit.get_recipe("button", None).unwrap();

    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();
    let installation_report = installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    let installed_files: Vec<&str> = installation_report
        .new_files
        .iter()
        .map(|file| file.destination_relative_path_name.as_str())
        .collect();
    assert_eq!(installed_files, ["templates/components/Button.html.twig"]);
}

#[test]
fn testShouldOverwriteFileNewerThanRecipeWhenConfirmed() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let mut installer = Installer::new(Filesystem::new(), Box::new(|_, _, _| Ok(true)));
    let kit = create_kit("shadcn");
    let recipe = kit.get_recipe("button", None).unwrap();
    let recipe_file = format!(
        "{}/templates/components/Button.html.twig",
        recipe.absolute_path
    );
    let installed_file = format!("{tmp_dir}/templates/components/Button.html.twig");

    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();
    Filesystem::new()
        .dump_file(installed_file.as_bytes(), b"Local changes")
        .unwrap();
    let recipe_mtime = fs::metadata(&recipe_file).unwrap().modified().unwrap();
    let newer: SystemTime = recipe_mtime + Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(&installed_file)
        .unwrap()
        .set_modified(newer)
        .unwrap();

    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    assert_eq!(read(&recipe_file), read(&installed_file));
}

#[test]
fn testCanInstallComponentIfForced() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let mut installer = Installer::new(
        Filesystem::new(),
        never_ask("The installer should not ask for confirmation since the file does not exist."),
    );
    let kit = create_kit("shadcn");
    let recipe = kit.get_recipe("button", None).unwrap();
    let target_file = format!("{tmp_dir}/templates/components/Button.html.twig");
    let source = format!(
        "{}/templates/components/Button.html.twig",
        recipe.absolute_path
    );

    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    assert!(StdPath::new(&target_file).exists());
    assert_eq!(read(&target_file), read(&source));

    installer
        .install_recipe(&kit, recipe, tmp_dir, true)
        .unwrap();

    assert!(StdPath::new(&target_file).exists());
    assert_eq!(read(&target_file), read(&source));
}

#[test]
fn testCanInstallComponentAndItsComponentDependencies() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let mut installer = Installer::new(
        Filesystem::new(),
        never_ask("The installer should not ask for confirmation since the file does not exist."),
    );
    let kit = create_kit("shadcn");

    let expected_files: Vec<String> = [
        "Table.html.twig",
        "Table/Body.html.twig",
        "Table/Caption.html.twig",
        "Table/Cell.html.twig",
        "Table/Footer.html.twig",
        "Table/Head.html.twig",
        "Table/Header.html.twig",
        "Table/Row.html.twig",
        "Button.html.twig",
        "Input.html.twig",
    ]
    .iter()
    .map(|file| format!("{tmp_dir}/templates/components/{file}"))
    .collect();

    for expected_file in &expected_files {
        assert!(!StdPath::new(expected_file).exists(), "{expected_file}");
    }

    for name in ["table", "button", "input"] {
        installer
            .install_recipe(&kit, kit.get_recipe(name, None).unwrap(), tmp_dir, false)
            .unwrap();
    }

    for expected_file in &expected_files {
        assert!(StdPath::new(expected_file).exists(), "{expected_file}");
    }
}
