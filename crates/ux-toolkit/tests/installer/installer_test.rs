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
use symfony_ux_toolkit::installer::{
    AskConfirmation, InstallationDirectories, InstallationReport, Installer,
};
use symfony_ux_toolkit::kit::{Kit, KitFactory, KitSynchronizer};
use symfony_ux_toolkit::recipe::RecipeSynchronizer;
use tempfile::TempDir;

use crate::support::{KitFiles, load_fixture_kit, local_kit_path, preg_match_all, symlink};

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
        InstallationDirectories::default(),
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
    let asked_files = Rc::new(RefCell::new(Vec::<(String, Vec<u8>)>::new()));
    let asked = Rc::clone(&asked_files);
    let mut installer = Installer::new(
        Filesystem::new(),
        Box::new(move |_question, existing_file, new_contents| {
            asked
                .borrow_mut()
                .push((existing_file.to_owned(), new_contents.to_owned()));
            Ok(true)
        }),
        InstallationDirectories::default(),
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
    let expected_new_contents = read(join(
        &recipe.absolute_path,
        "templates/components/Button.html.twig",
    ));
    assert_eq!(
        *asked_files.borrow(),
        [(expected_existing_file, expected_new_contents)]
    );
}

#[test]
fn testShouldNotAskIfFileIsIdentical() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let mut installer = Installer::new(
        Filesystem::new(),
        never_ask("The installer should not ask for confirmation since the file is identical."),
        InstallationDirectories::default(),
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
    let mut installer = Installer::new(
        Filesystem::new(),
        Box::new(|_, _, _| Ok(true)),
        InstallationDirectories::default(),
    );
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
        InstallationDirectories::default(),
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
        InstallationDirectories::default(),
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

/// `createInstaller($directories)`: it must not ask for confirmation.
fn create_installer(directories: InstallationDirectories) -> Installer<'static> {
    Installer::new(
        Filesystem::new(),
        never_ask("The installer should not ask for confirmation."),
        directories,
    )
}

/// `new InstallationDirectories('templates/components', 'ui', 'assets/controllers', 'ui')`.
fn ui_directories() -> InstallationDirectories {
    InstallationDirectories::new(
        "templates/components",
        Some("ui"),
        "assets/controllers",
        Some("ui"),
    )
    .unwrap()
}

/// The destinations of the report's files.
fn installed_files(report: &InstallationReport) -> Vec<&str> {
    report
        .new_files
        .iter()
        .map(|file| file.destination_relative_path_name.as_str())
        .collect()
}

fn read_text(path: &str) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn testInstallsInTheConfiguredDirectories() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let directories = InstallationDirectories::new(
        "templates/components",
        Some("ui"),
        "assets/js/controllers",
        None,
    );
    let mut installer = create_installer(directories.unwrap());
    let kit = create_kit("shadcn");

    let report = installer
        .install_recipe(
            &kit,
            kit.get_recipe("dialog", None).unwrap(),
            tmp_dir,
            false,
        )
        .unwrap();

    let installed_files = installed_files(&report);
    for file in [
        "templates/components/ui/Dialog.html.twig",
        "templates/components/ui/Dialog/Content.html.twig",
        "assets/js/controllers/dialog_controller.js",
    ] {
        assert!(installed_files.contains(&file), "{installed_files:?}");
        assert!(StdPath::new(&format!("{tmp_dir}/{file}")).is_file());
    }
    assert!(!StdPath::new(&format!("{tmp_dir}/assets/controllers")).exists());
}

#[test]
fn testPrefixesTheComponentsAndControllersInstalledInSubDirectories() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let kit = create_kit("shadcn");
    let recipe = kit.get_recipe("alert-dialog", None).unwrap();

    create_installer(ui_directories())
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    let source_dir = format!("{}/templates/components", recipe.absolute_path);
    let installed_dir = format!("{tmp_dir}/templates/components/ui");
    let source_action = read_text(&format!("{source_dir}/AlertDialog/Action.html.twig"));
    let installed_action = read_text(&format!("{installed_dir}/AlertDialog/Action.html.twig"));
    assert!(source_action.contains("<twig:Button"));
    assert!(installed_action.contains("<twig:ui:Button"));
    assert!(!installed_action.contains("<twig:Button"));

    let has_controller = |contents: &str, identifier: &str| {
        let pattern = format!(r#"/data-controller['"]?\s*[:=]\s*['"]{identifier}['"]/"#);
        !preg_match_all(&pattern, contents).is_empty()
    };
    assert!(has_controller(
        &read_text(&format!("{source_dir}/AlertDialog.html.twig")),
        "alert-dialog"
    ));
    assert!(has_controller(
        &read_text(&format!("{installed_dir}/AlertDialog.html.twig")),
        "ui--alert-dialog"
    ));
    let controller = format!("{tmp_dir}/assets/controllers/ui/alert_dialog_controller.js");
    assert!(StdPath::new(&controller).is_file());
}

#[test]
fn testLeavesTheFilesCopiedWithoutPlaceholdersUntouched() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let kit = load_fixture_kit("with-renamed-copy-files");
    let recipe = kit.get_recipe("notice", None).unwrap();

    create_installer(ui_directories())
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    assert_eq!(
        read(format!("{}/ui/Notice.html.twig", recipe.absolute_path)),
        read(format!("{tmp_dir}/templates/components/Notice.html.twig"))
    );
    assert!(!StdPath::new(&format!("{tmp_dir}/templates/components/ui")).exists());
}

#[test]
fn testInstallsTheKitFilesWithTheRecipe() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let kit_files = KitFiles::new();
    let kit = kit_files.kit();

    let report = create_installer(InstallationDirectories::default())
        .install_recipe(
            &kit,
            kit.get_recipe("button", None).unwrap(),
            tmp_dir,
            false,
        )
        .unwrap();

    assert_eq!(
        installed_files(&report),
        [
            "assets/fonts/Inter-Regular.woff2",
            "assets/fonts/Inter-SemiBold.woff2",
            "templates/components/Button.html.twig",
        ]
    );
    for font in ["Inter-Regular.woff2", "Inter-SemiBold.woff2"] {
        assert_eq!(
            read(format!("{}/assets/fonts/{font}", kit.absolute_path)),
            read(format!("{tmp_dir}/assets/fonts/{font}"))
        );
    }
}

#[test]
fn testAsksBeforeOverwritingAChangedKitFile() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let asked_files = Rc::new(RefCell::new(Vec::<String>::new()));
    let asked = Rc::clone(&asked_files);
    let mut installer = Installer::new(
        Filesystem::new(),
        Box::new(move |_question, existing_file, _new_contents| {
            asked.borrow_mut().push(existing_file.to_owned());
            Ok(false)
        }),
        InstallationDirectories::default(),
    );
    let kit_files = KitFiles::new();
    let kit = kit_files.kit();
    let recipe = kit.get_recipe("button", None).unwrap();
    let font = join(tmp_dir, "assets/fonts/Inter-Regular.woff2");

    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();
    fs::write(&font, "my own font").unwrap();
    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    assert_eq!(*asked_files.borrow(), [font.as_str()]);
    assert_eq!(read_text(&font), "my own font");
}

#[test]
fn testAsksWithTheRewrittenContents() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let asked_files = Rc::new(RefCell::new(Vec::<(String, Vec<u8>)>::new()));
    let asked = Rc::clone(&asked_files);
    let mut installer = Installer::new(
        Filesystem::new(),
        Box::new(move |_question, existing_file, new_contents| {
            asked
                .borrow_mut()
                .push((existing_file.to_owned(), new_contents.to_owned()));
            Ok(false)
        }),
        ui_directories(),
    );
    let kit = create_kit("shadcn");
    let recipe = kit.get_recipe("alert-dialog", None).unwrap();
    let action = "templates/components/ui/AlertDialog/Action.html.twig";
    let installed_action = join(tmp_dir, action);

    installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();
    let expected_new_contents = read(&installed_action);
    fs::write(&installed_action, "Local changes").unwrap();

    let report = installer
        .install_recipe(&kit, recipe, tmp_dir, false)
        .unwrap();

    assert_eq!(
        *asked_files.borrow(),
        [(installed_action.clone(), expected_new_contents)]
    );
    assert_eq!(read_text(&installed_action), "Local changes");
    assert!(!installed_files(&report).contains(&action));
}

/// Installs the shadcn recipe `recipe` in `project`, which must refuse to
/// write `file` through a link.
#[track_caller]
fn refuses_link(recipe: &str, project: &str, file: &str) {
    let kit = create_kit("shadcn");
    let recipe = kit.get_recipe(recipe, None).unwrap();

    let error = create_installer(InstallationDirectories::default())
        .install_recipe(&kit, recipe, project, false)
        .unwrap_err();

    assert!(error.is_a("RuntimeException"), "{error}");
    assert_eq!(
        error.message(),
        format!(
            "Refusing to write \"{file}\": a symbolic link leads it out of the target directory."
        )
    );
}

#[test]
fn testRefusesToWriteThroughADirectoryLinkThatLeavesTheDestination() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    fs::create_dir(format!("{tmp_dir}/project")).unwrap();
    fs::create_dir(format!("{tmp_dir}/outside")).unwrap();
    if !symlink(
        &format!("{tmp_dir}/outside"),
        &format!("{tmp_dir}/project/templates"),
    ) {
        return;
    }

    refuses_link(
        "button",
        &format!("{tmp_dir}/project"),
        "templates/components/Button.html.twig",
    );

    assert!(!StdPath::new(&format!("{tmp_dir}/outside/components")).exists());
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows does not support creating \"broken\" symlinks"
)]
fn testRefusesToWriteThroughADanglingFileLinkThatLeavesTheDestination() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    fs::create_dir_all(format!("{tmp_dir}/project/templates/components")).unwrap();
    fs::create_dir(format!("{tmp_dir}/outside")).unwrap();
    assert!(symlink(
        &format!("{tmp_dir}/outside/Button.html.twig"),
        &format!("{tmp_dir}/project/templates/components/Button.html.twig"),
    ));

    refuses_link(
        "button",
        &format!("{tmp_dir}/project"),
        "templates/components/Button.html.twig",
    );

    assert!(!StdPath::new(&format!("{tmp_dir}/outside/Button.html.twig")).exists());
}

#[test]
fn testWritesNothingWhenALinkLeadsAFileOutOfTheDestination() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    fs::create_dir_all(format!("{tmp_dir}/project/templates/components")).unwrap();
    fs::create_dir(format!("{tmp_dir}/outside")).unwrap();
    if !symlink(
        &format!("{tmp_dir}/outside"),
        &format!("{tmp_dir}/project/templates/components/Table"),
    ) {
        return;
    }

    refuses_link(
        "table",
        &format!("{tmp_dir}/project"),
        "templates/components/Table/Body.html.twig",
    );

    let table = format!("{tmp_dir}/project/templates/components/Table.html.twig");
    assert!(!StdPath::new(&table).exists());
    assert!(!StdPath::new(&format!("{tmp_dir}/outside/Body.html.twig")).exists());
}

#[test]
fn testInstallsThroughLinksThatStayInTheDestination() {
    let tmp = tmp_dir();
    let tmp_dir = tmp.path().to_str().unwrap();
    let project = format!("{tmp_dir}/project");
    fs::create_dir_all(format!("{project}/resources/views")).unwrap();
    if !symlink(&project, &format!("{tmp_dir}/current"))
        || !symlink(
            &format!("{project}/resources/views"),
            &format!("{project}/templates"),
        )
    {
        return;
    }
    let kit = create_kit("shadcn");

    create_installer(InstallationDirectories::default())
        .install_recipe(
            &kit,
            kit.get_recipe("button", None).unwrap(),
            &format!("{tmp_dir}/current"),
            false,
        )
        .unwrap();

    let installed = format!("{project}/resources/views/components/Button.html.twig");
    assert!(StdPath::new(&installed).is_file());
}
