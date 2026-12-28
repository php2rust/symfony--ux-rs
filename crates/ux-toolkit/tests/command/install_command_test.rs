//! Upstream: symfony/ux-toolkit tests/Command/InstallCommandTest.php
//!
//! Upstream runs `ux:install` from the test kernel with zenstruck's console
//! tester: a run is interactive only when it has inputs, and decorated only
//! with `--ansi`. The kernel's registry factory holds the local registry.

use std::any::Any;
use std::env::{current_dir, set_current_dir};
use std::fs;
use std::path::{Path as StdPath, PathBuf};
use std::process::Command as StdCommand;

use php_value::{Key, PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_filesystem::{Filesystem, Path};
use symfony_process::env;
use symfony_ux_toolkit::command::InstallCommand;
use symfony_ux_toolkit::exception::Result;
use symfony_ux_toolkit::installer::InstallationDirectories;
use symfony_ux_toolkit::kit::Kit;
use symfony_ux_toolkit::registry::{LocalRegistry, RegistryFactory, RegistryInterface, Type};
use tempfile::TempDir;

use crate::support::{fixture_kit_path, kits_dir, load_kit_at, local_kit_path};
use crate::test_kernel::one_at_a_time;

/// `$this->tmpDir`: an empty temporary directory.
#[fixture]
fn tmp_dir() -> TempDir {
    tempfile::Builder::new()
        .prefix("ux_toolkit_test_")
        .tempdir()
        .unwrap()
}

fn dir(tmp_dir: &TempDir) -> String {
    tmp_dir.path().to_str().unwrap().to_owned()
}

/// The status code and the display of one run.
struct Run {
    status: i64,
    output: String,
}

impl Run {
    #[track_caller]
    fn assert_successful(&self) -> &Self {
        assert_eq!(self.status, 0, "{}", self.output);
        self
    }

    #[track_caller]
    fn assert_faulty(&self) -> &Self {
        assert!(self.status > 0, "{}", self.output);
        self
    }

    #[track_caller]
    fn assert_output_contains(&self, expected: &str) -> &Self {
        assert!(
            self.output.contains(expected),
            "{}\ndoes not contain\n{expected}",
            self.output
        );
        self
    }

    #[track_caller]
    fn assert_output_not_contains(&self, expected: &str) -> &Self {
        assert!(
            !self.output.contains(expected),
            "{}\ncontains\n{expected}",
            self.output
        );
        self
    }
}

/// The kernel's `ux_toolkit.registry.registry_factory` service.
fn registry_factory() -> RegistryFactory {
    RegistryFactory::new(vec![(Type::Local, Box::new(LocalRegistry::default()))])
}

/// Runs `ux:install` with `args`: interactive when `inputs` has answers.
fn run(registry_factory: RegistryFactory, args: PhpArray, inputs: &[&str], decorated: bool) -> Run {
    run_in(
        registry_factory,
        InstallationDirectories::default(),
        args,
        inputs,
        decorated,
    )
}

/// [`run()`] with the installation directories `directories`.
fn run_in(
    registry_factory: RegistryFactory,
    directories: InstallationDirectories,
    args: PhpArray,
    inputs: &[&str],
    decorated: bool,
) -> Run {
    let mut tester = CommandTester::new(
        InstallCommand::command(registry_factory, Filesystem::new(), directories).unwrap(),
    );
    tester.set_inputs(inputs.iter().copied());
    let status = tester
        .execute(
            args,
            ExecuteOptions {
                interactive: Some(!inputs.is_empty()),
                decorated: Some(decorated),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    Run {
        status,
        output: tester.get_display(false).unwrap(),
    }
}

/// `consoleCommand('ux:install <recipe> [--kit=<kit>] --destination=<dir>')`.
fn install(recipe: &str, kit: Option<&str>, destination: &str, inputs: &[&str]) -> Run {
    install_decorated(recipe, kit, destination, inputs, false)
}

fn install_decorated(
    recipe: &str,
    kit: Option<&str>,
    destination: &str,
    inputs: &[&str],
    decorated: bool,
) -> Run {
    let mut args = php_array! { "recipe" => recipe, "--destination" => destination };
    if let Some(kit) = kit {
        args.insert(Key::from("--kit"), Value::from(kit));
    }
    run(registry_factory(), args, inputs, decorated)
}

fn normalize(path: &str) -> String {
    String::from_utf8(Path::normalize(path.as_bytes())).unwrap()
}

#[rstest]
fn testShouldAbleToInstallComponentTableAndItsDependencies(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    let expected_files: Vec<(&str, String)> = [
        "Table.html.twig",
        "Table/Body.html.twig",
        "Table/Caption.html.twig",
        "Table/Cell.html.twig",
        "Table/Footer.html.twig",
        "Table/Head.html.twig",
        "Table/Header.html.twig",
        "Table/Row.html.twig",
    ]
    .into_iter()
    .map(|f| (f, normalize(&format!("{tmp}/templates/components/{f}"))))
    .collect();

    for (_, expected_file) in &expected_files {
        assert!(!StdPath::new(expected_file).exists());
    }

    let result = install("table", None, &tmp, &[]);
    result
        .assert_successful()
        .assert_output_contains(r#"Installing recipe "table" from the Shadcn UI kit..."#)
        .assert_output_contains("[OK] The recipe has been installed.");

    // Files should be created
    for (file_name, expected_file) in &expected_files {
        result.assert_output_contains(expected_file);
        assert_eq!(
            fs::read_to_string(format!(
                "{}/shadcn/table/templates/components/{file_name}",
                kits_dir()
            ))
            .unwrap(),
            fs::read_to_string(expected_file).unwrap()
        );
    }
}

/// The anonymous registry of `createInstallCommand()`: the same kit for
/// every name.
#[derive(Debug)]
struct OneKitRegistry(String);

impl OneKitRegistry {
    /// The registry factory with this registry only.
    fn factory(kit_path: String) -> RegistryFactory {
        RegistryFactory::new(vec![(Type::Local, Box::new(Self(kit_path)))])
    }
}

impl RegistryInterface for OneKitRegistry {
    fn get_kit(&self, _kit_name: &str) -> Result<Kit> {
        Ok(load_kit_at(&self.0))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A recipe is free to copy its files to a directory that is not named after
/// the source one, so the report must name where each file landed, not where
/// it came from.
#[rstest]
fn testShouldReportWhereTheInstalledFilesLanded(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    let registry_factory = OneKitRegistry::factory(fixture_kit_path("with-renamed-copy-files"));

    let result = run(
        registry_factory,
        php_array! {
            "recipe" => "notice",
            "--kit" => "with-renamed-copy-files",
            "--destination" => tmp.as_str(),
        },
        &[],
        false,
    );

    result.assert_successful();
    assert!(StdPath::new(&format!("{tmp}/templates/components/Notice.html.twig")).exists());
    result
        .assert_output_contains(&normalize(&format!(
            "{tmp}/templates/components/Notice.html.twig"
        )))
        .assert_output_not_contains(&normalize(&format!("{tmp}/ui/Notice.html.twig")));
}

/// `ux:install alert-dialog --kit=shadcn` with the subdirectory `ui` of
/// the default directories.
fn install_alert_dialog_in_ui(tmp: &str, inputs: &[&str]) -> Run {
    run_in(
        OneKitRegistry::factory(local_kit_path("shadcn")),
        InstallationDirectories::new(
            "templates/components",
            Some("ui"),
            "assets/controllers",
            Some("ui"),
        )
        .unwrap(),
        php_array! {
            "recipe" => "alert-dialog",
            "--kit" => "shadcn",
            "--destination" => tmp,
        },
        inputs,
        false,
    )
}

#[rstest]
fn testShouldInstallInTheConfiguredDirectories(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);

    install_alert_dialog_in_ui(&tmp, &[])
        .assert_successful()
        .assert_output_contains(&normalize(&format!(
            "{tmp}/templates/components/ui/AlertDialog.html.twig"
        )))
        .assert_output_contains(&normalize(&format!(
            "{tmp}/assets/controllers/ui/alert_dialog_controller.js"
        )));

    let action = format!("{tmp}/templates/components/ui/AlertDialog/Action.html.twig");
    assert!(
        fs::read_to_string(action)
            .unwrap()
            .contains("<twig:ui:Button")
    );
}

#[rstest]
fn testShouldShowTheDiffWithTheRewrittenFileBeforeAskingToOverwriteIt(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    let installed_file = format!("{tmp}/templates/components/ui/AlertDialog/Action.html.twig");
    install_alert_dialog_in_ui(&tmp, &[]).assert_successful();
    let local_content = fs::read_to_string(&installed_file)
        .unwrap()
        .replace("twig:ui:Button", "twig:Button");
    fs::write(&installed_file, &local_content).unwrap();

    let result = install_alert_dialog_in_ui(&tmp, &["no"]);

    result
        .assert_successful()
        .assert_output_contains("\n-<twig:Button ")
        .assert_output_contains("\n+<twig:ui:Button ")
        .assert_output_contains("already exists. Do you want to overwrite it?");
    assert_eq!(fs::read_to_string(installed_file).unwrap(), local_content);
}

#[rstest]
fn testShouldSuggestFrontendInstallationCommands(tmp_dir: TempDir) {
    install("button", Some("flowbite-4"), &dir(&tmp_dir), &[])
        .assert_successful()
        .assert_output_contains("npm install --save flowbite@^4")
        .assert_output_contains(
            "php bin/console importmap:require flowbite@^4 flowbite/dist/flowbite.min.css@^4",
        );
}

#[rstest]
fn testShouldSuggestBootstrapDependencies(tmp_dir: TempDir) {
    install("button", Some("bootstrap"), &dir(&tmp_dir), &[])
        .assert_successful()
        .assert_output_contains("npm install --save bootstrap@^5.3.9")
        .assert_output_contains(
            "php bin/console importmap:require bootstrap bootstrap/dist/css/bootstrap.min.css",
        );
}

#[rstest]
fn testShouldFailAndSuggestAlternativeRecipesWhenKitIsExplicit(tmp_dir: TempDir) {
    install("a", Some("shadcn"), &dir(&tmp_dir), &[])
        .assert_faulty()
        .assert_output_contains(r#"[WARNING] The recipe "a" does not exist"#)
        .assert_output_contains(r#"Possible alternatives: "accordion", "alert", "alert-dialog""#);
}

#[rstest]
fn testShouldResolveRecipeNameCaseInsensitively(tmp_dir: TempDir) {
    install("Alert", None, &dir(&tmp_dir), &["Shadcn UI"])
        .assert_successful()
        .assert_output_contains(
            r#"The recipe "alert" exists in multiple Kits. Which one do you want to use?"#,
        )
        .assert_output_contains(r#"Installing recipe "alert" from the Shadcn UI kit..."#)
        .assert_output_contains("[OK] The recipe has been installed.");
}

#[rstest]
fn testShouldResolveRecipeNameCaseInsensitivelyWithExplicitKit(tmp_dir: TempDir) {
    install("Alert", Some("shadcn"), &dir(&tmp_dir), &[])
        .assert_successful()
        .assert_output_contains(r#"Installing recipe "alert" from the Shadcn UI kit..."#)
        .assert_output_contains("[OK] The recipe has been installed.")
        .assert_output_not_contains("does not exist");
}

#[rstest]
fn testShouldFailWhenComponentDoesNotExist(tmp_dir: TempDir) {
    install("unknown", None, &dir(&tmp_dir), &[])
        .assert_faulty()
        .assert_output_contains(r#"The recipe "unknown" does not exist"#);
}

#[rstest]
fn testShouldSuggestAlternativesFromAllKitsWhenRecipeDoesNotExist(tmp_dir: TempDir) {
    install("but", None, &dir(&tmp_dir), &[])
        .assert_faulty()
        .assert_output_contains(r#"The recipe "but" does not exist in any official kit"#)
        .assert_output_contains("Possible alternatives:")
        .assert_output_contains("button");
}

/// Upstream's second run calls `assertFaulty()`, but zenstruck's
/// `assertFaulty()` is `Assert::that($statusCode > 0)` with no expectation,
/// which checks nothing: the PHP command returns 0 there (recorded with the
/// upstream test). This port checks the status the command returns.
#[rstest]
fn testShouldWarnWhenComponentFileAlreadyExistsInNonInteractiveMode(tmp_dir: TempDir) {
    let destination = dir(&tmp_dir);
    install("badge", None, &destination, &[]).assert_successful();
    Filesystem::new()
        .dump_file(
            format!("{destination}/templates/components/Badge.html.twig").as_bytes(),
            b"Local changes\n",
        )
        .unwrap();

    install("badge", None, &destination, &[])
        .assert_successful()
        .assert_output_contains("[WARNING] The recipe has not been installed.")
        .assert_output_not_contains("Local changes");
}

/// Installs the shadcn button into `tmp`, then replaces
/// `variant = 'default',` in the installed file with `local`.
fn install_button_with_local_variant(tmp: &str, local: &str) -> (String, String) {
    install("button", Some("shadcn"), tmp, &[]).assert_successful();
    let installed_file = format!("{tmp}/templates/components/Button.html.twig");
    let local_content = fs::read_to_string(&installed_file)
        .unwrap()
        .replace("variant = 'default',", local);
    Filesystem::new()
        .dump_file(installed_file.as_bytes(), local_content.as_bytes())
        .unwrap();
    (installed_file, local_content)
}

#[rstest]
fn testShouldShowDiffBeforeAskingToOverwriteFile(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    let (installed_file, local_content) =
        install_button_with_local_variant(&tmp, "variant = '<info>outline</info>',");

    install("button", Some("shadcn"), &tmp, &["no"])
        .assert_successful()
        .assert_output_contains("\n-    variant = '<info>outline</info>',\n")
        .assert_output_contains("\n+    variant = 'default',\n")
        .assert_output_not_contains("diff --git")
        .assert_output_contains("already exists. Do you want to overwrite it?");
    assert_eq!(fs::read_to_string(installed_file).unwrap(), local_content);
}

#[rstest]
fn testShouldShowColoredDiffWhenOutputIsDecorated(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    install_button_with_local_variant(&tmp, "variant = 'outline',");

    let result = install_decorated("button", Some("shadcn"), &tmp, &["no"], true);

    result.assert_output_contains("\x1b[31;7moutline\x1b[39;27m");
}

#[rstest]
fn testShouldNotColorDiffWhenOutputIsNotDecorated(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    install_button_with_local_variant(&tmp, "variant = 'outline',");

    env::set_env("GIT_CONFIG_COUNT", Some(Value::from("1")));
    env::set_env("GIT_CONFIG_KEY_0", Some(Value::from("color.ui")));
    env::set_env("GIT_CONFIG_VALUE_0", Some(Value::from("always")));
    let result = install("button", Some("shadcn"), &tmp, &["no"]);
    env::set_env("GIT_CONFIG_COUNT", None);
    env::set_env("GIT_CONFIG_KEY_0", None);
    env::set_env("GIT_CONFIG_VALUE_0", None);

    result
        .assert_output_contains("\n-    variant = 'outline',\n")
        .assert_output_not_contains("\x1b[");
}

/// Restores the working directory, also when the test fails.
struct WorkingDirectory(PathBuf);

impl WorkingDirectory {
    fn change(path: &str) -> Self {
        let previous = Self(current_dir().unwrap());
        set_current_dir(path).unwrap();
        previous
    }
}

impl Drop for WorkingDirectory {
    fn drop(&mut self) {
        set_current_dir(&self.0).unwrap();
    }
}

#[rstest]
fn testShouldNotUseTheGitConfigurationOfTheProjectToShowTheDiff(tmp_dir: TempDir) {
    // The kernel tests must not see the changed working directory.
    let _one = one_at_a_time();
    let tmp = dir(&tmp_dir);
    let git = StdCommand::new("git")
        .args(["init", "--quiet"])
        .current_dir(&tmp)
        .status()
        .unwrap();
    assert!(git.success());
    let mut config = fs::read_to_string(format!("{tmp}/.git/config")).unwrap();
    config.push_str("[filter \"project\"]\n\tclean = \"echo ran > filter-ran.txt; cat\"\n");
    fs::write(format!("{tmp}/.git/config"), config).unwrap();
    Filesystem::new()
        .dump_file(
            format!("{tmp}/.git/info/attributes").as_bytes(),
            b"* filter=project\n",
        )
        .unwrap();
    install_button_with_local_variant(&tmp, "variant = 'outline',");

    let result = {
        let _previous = WorkingDirectory::change(&tmp);
        install("button", Some("shadcn"), &tmp, &["no"])
    };

    result
        .assert_successful()
        .assert_output_contains("\n-    variant = 'outline',\n")
        .assert_output_contains("\n+    variant = 'default',\n");
    assert!(!StdPath::new(&format!("{tmp}/filter-ran.txt")).exists());
}

#[rstest]
fn testShouldAskWithoutDiffWhenGitIsNotAvailable(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    install("button", Some("shadcn"), &tmp, &[]).assert_successful();
    Filesystem::new()
        .dump_file(
            format!("{tmp}/templates/components/Button.html.twig").as_bytes(),
            b"Local changes\n",
        )
        .unwrap();

    let path = env::getenv("PATH").map(|p| String::from_utf8(p).unwrap());
    env::putenv("PATH", Some(&tmp));
    let result = install("button", Some("shadcn"), &tmp, &["no"]);
    env::putenv("PATH", path.as_deref());

    result
        .assert_successful()
        .assert_output_contains("already exists. Do you want to overwrite it?")
        .assert_output_not_contains("Local changes");
}

#[rstest]
fn testShouldNotAskToOverwriteIdenticalFile(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    install("button", Some("shadcn"), &tmp, &[]).assert_successful();

    install("button", Some("shadcn"), &tmp, &["no"])
        .assert_successful()
        .assert_output_not_contains("already exists")
        .assert_output_contains("[OK] The recipe has been installed.");
}

/// `createKit($recipeDirectory, $recipeName, $copyFiles, $files)`: a kit
/// with one recipe, whose file `ui/Notice.html.twig` goes to `destination`.
fn create_kit(tmp: &str, recipe_directory: &str, recipe_name: &str, destination: &str) -> String {
    let kit_path = format!("{tmp}/kit");
    for (file, contents) in [
        (
            "manifest.json".to_owned(),
            r#"{"name": "kit", "description": "Kit", "license": "MIT", "homepage": "https://ux.symfony.com/"}"#.to_owned(),
        ),
        (
            format!("{recipe_directory}/manifest.json"),
            format!(
                r#"{{"type": "component", "name": "{recipe_name}", "copy-files": {{"ui/": "{destination}"}}}}"#
            ),
        ),
        (
            format!("{recipe_directory}/ui/Notice.html.twig"),
            "<div>Notice</div>\n".to_owned(),
        ),
    ] {
        Filesystem::new()
            .dump_file(format!("{kit_path}/{file}").as_bytes(), contents.as_bytes())
            .unwrap();
    }
    kit_path
}

#[rstest]
fn testShouldPrintTheNamesOfTheRecipesLiterally(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    let kit_path = create_kit(
        &tmp,
        "notice",
        "<comment>Notice</comment>",
        "templates/components/",
    );
    let project = format!("{tmp}/project");

    let result = run(
        OneKitRegistry::factory(kit_path),
        php_array! { "--kit" => "kit", "--destination" => project.as_str() },
        &["notice"],
        false,
    );

    result
        .assert_successful()
        .assert_output_contains("[notice] <comment>Notice</comment>");
    let installed_file = format!("{project}/templates/components/Notice.html.twig");
    assert!(StdPath::new(&installed_file).is_file());
}

#[rstest]
#[cfg_attr(
    windows,
    ignore = "Windows does not allow \"<\" and \">\" in file names"
)]
fn testShouldPrintThePathsOfAKitLiterally(tmp_dir: TempDir) {
    let tmp = dir(&tmp_dir);
    let kit_path = create_kit(&tmp, "<info>notice", "Notice", "templates/<comment>ui/");
    let project = format!("{tmp}/project");
    let installed_file = format!("{project}/templates/<comment>ui/Notice.html.twig");
    let install = |inputs: &[&str]| {
        run(
            OneKitRegistry::factory(kit_path.clone()),
            php_array! {
                "recipe" => "<info>notice",
                "--kit" => "kit",
                "--destination" => project.as_str(),
            },
            inputs,
            false,
        )
    };

    install(&[])
        .assert_successful()
        .assert_output_contains("Installing recipe \"<info>notice\" from the kit kit...")
        .assert_output_contains(&format!(" * {installed_file}"));

    fs::write(&installed_file, "<div>Local</div>\n").unwrap();
    let mut result = install(&["no"]);

    result.output = result
        .output
        .split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ");
    result.assert_successful().assert_output_contains(&format!(
        "File \"{installed_file}\" already exists. Do you want to overwrite it?"
    ));
}
