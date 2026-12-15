//! Upstream: symfony/ux-toolkit tests/Command/LintKitCommandTest.php

use php_value::{PhpArray, php_array};
use symfony_console::command::command::Command;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::command::LintKitCommand;
use symfony_ux_toolkit::kit::lint::KitLinter;
use symfony_ux_toolkit::kit::{KitFactory, KitSynchronizer};
use symfony_ux_toolkit::recipe::RecipeSynchronizer;

use crate::support::fixture_kit_path;

fn create_command() -> Command {
    let kit_factory = KitFactory::new(
        Filesystem::new(),
        KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
    );

    LintKitCommand::command(kit_factory, Box::new(|| KitLinter::new(Vec::new()))).unwrap()
}

/// `TestCommand::for($command)->...->execute()`: the status code and the
/// output.
fn execute(input: PhpArray) -> (i64, String) {
    let mut tester = CommandTester::new(create_command());
    let status = tester
        .execute(
            input,
            ExecuteOptions {
                interactive: Some(false),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    (status, tester.get_display(true).unwrap())
}

#[test]
fn testLintBrokenFixtureReportsErrors() {
    let (status, output) = execute(php_array! { "kit-path" => fixture_kit_path("lint-broken") });
    assert_ne!(status, 0, "{output}");

    let output = output.replace("\r\n", "\n");

    assert!(
        output.contains(
            "button
------

❌ copy-files.missing (missing-dir/)
    copy-files source \"missing-dir/\" does not exist.

❌ dependencies.recipe.unknown
    Recipe dependency \"does-not-exist\" does not exist in this kit."
        ),
        "{output}"
    );

    assert!(
        output.contains(
            "orphan
------

❌ manifest.missing
    Directory \"orphan/\" looks like a recipe but contains no \"manifest.json\"."
        ),
        "{output}"
    );

    assert!(
        output.contains(
            "widget
------

⚠️ js.import.undeclared (assets/controllers/widget_controller.js)
    JS import \"lodash\" is not declared in dependencies.npm or dependencies.importmap.

⚠️ stimulus.controller.missing (components/Widget.html.twig)
    Template references Stimulus controller \"undeclared-widget\" but no matching file \"assets/controllers/undeclared_widget_controller.js\" was found in the recipe."
        ),
        "{output}"
    );

    assert!(
        output.contains("[ERROR] 3 error(s), 3 warning(s)."),
        "{output}"
    );
}

#[test]
fn testWarningsOnlyExitsSuccessfullyByDefault() {
    let (status, output) = execute(php_array! { "kit-path" => fixture_kit_path("lint-stimulus") });

    assert_eq!(status, 0, "{output}");
    assert!(output.contains("[WARNING]"), "{output}");
    assert!(!output.contains("[ERROR]"), "{output}");
}

#[test]
fn testFailOnWarningExitsAsFailure() {
    let (status, output) = execute(php_array! {
        "kit-path" => fixture_kit_path("lint-stimulus"),
        "--fail-on-warning" => true,
    });

    assert_ne!(status, 0, "{output}");
    assert!(output.contains("[ERROR]"), "{output}");
}
