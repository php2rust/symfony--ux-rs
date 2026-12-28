//! Upstream: symfony/ux-toolkit tests/Command/DebugKitCommandTest.php

use php_value::php_array;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::command::DebugKitCommand;
use symfony_ux_toolkit::kit::{KitFactory, KitSynchronizer};
use symfony_ux_toolkit::recipe::RecipeSynchronizer;

use crate::support::{fixture_kit_path, local_kit_path};

/// `consoleCommand('ux:toolkit:debug-kit <kitPath>')->execute()`: the
/// status code and the output.
fn execute(kit_path: String) -> (i64, String) {
    let kit_factory = KitFactory::new(
        Filesystem::new(),
        KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
    );
    let mut tester = CommandTester::new(DebugKitCommand::command(kit_factory).unwrap());
    let status = tester
        .execute(
            php_array! { "kit-path" => kit_path },
            ExecuteOptions {
                interactive: Some(false),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    (status, tester.get_display(false).unwrap())
}

#[track_caller]
fn assert_output_contains(output: &str, lines: &[&str]) {
    let expected = lines.join("\n");
    assert!(
        output.contains(&expected),
        "{output}\ndoes not contain\n{expected}"
    );
}

#[test]
fn testShouldBeAbleToDebugShadcnKit() {
    let (status, output) = execute(local_kit_path("shadcn"));

    assert_eq!(status, 0, "{output}");
    // Kit details
    assert_output_contains(&output, &["Name       Shadcn"]);
    assert_output_contains(
        &output,
        &["Homepage   https://ux.symfony.com/toolkit/kits/shadcn"],
    );
    assert_output_contains(&output, &["License    MIT"]);
    // Components details
    assert_output_contains(
        &output,
        &[
            r#"+--------------+------------------------ Recipe: "avatar" ----------------------------------------+"#,
            "| File(s)      | templates/components/Avatar.html.twig                                            |",
            "|              | templates/components/Avatar/Badge.html.twig                                      |",
            "|              | templates/components/Avatar/Fallback.html.twig                                   |",
            "|              | templates/components/Avatar/Group.html.twig                                      |",
            "|              | templates/components/Avatar/GroupCount.html.twig                                 |",
            "|              | templates/components/Avatar/Image.html.twig                                      |",
            "| Dependencies | twig/html-extra:^3.24.0                                                          |",
            "|              | symfony/ux-twig-component:^3.5                                                   |",
            "|              | tales-from-a-dev/twig-tailwind-extra:^1.3.0                                      |",
            "+--------------+----------------------------------------------------------------------------------+",
        ],
    );
    assert_output_contains(
        &output,
        &[
            r#"+--------------+------------------------- Recipe: "table" ----------------------------------------+"#,
            "| File(s)      | templates/components/Table.html.twig                                             |",
            "|              | templates/components/Table/Body.html.twig                                        |",
            "|              | templates/components/Table/Caption.html.twig                                     |",
            "|              | templates/components/Table/Cell.html.twig                                        |",
            "|              | templates/components/Table/Footer.html.twig                                      |",
            "|              | templates/components/Table/Head.html.twig                                        |",
            "|              | templates/components/Table/Header.html.twig                                      |",
            "|              | templates/components/Table/Row.html.twig                                         |",
            "| Dependencies | twig/html-extra:^3.24.0                                                          |",
            "|              | symfony/ux-twig-component:^3.5                                                   |",
            "|              | tales-from-a-dev/twig-tailwind-extra:^1.3.0                                      |",
            "+--------------+----------------------------------------------------------------------------------+",
        ],
    );
}

#[test]
fn testShouldBeAbleToDebugFixtureKitWithManyDependencies() {
    let (status, output) = execute(fixture_kit_path("with-many-dependencies"));

    assert_eq!(status, 0, "{output}");
    // Kit details
    assert_output_contains(&output, &["Name       With many dependencies"]);
    assert_output_contains(&output, &["Homepage   https://ux.symfony.com"]);
    assert_output_contains(&output, &["License    MIT"]);
    // Components details
    assert_output_contains(
        &output,
        &[
            r#"+--------------+------------------------- Recipe: "alert" ----------------------------------------+"#,
            "| File(s)      | N/A                                                                              |",
            "| Dependencies | button                                                                           |",
            "|              | twig/html-extra:^3.12.0                                                          |",
            "|              | tales-from-a-dev/twig-tailwind-extra:^1.0.0                                      |",
            "|              | tailwindcss@^4.0.0                                                               |",
            "|              | @tailwindplus/elements@1                                                         |",
            "|              | @hotwired/stimulus                                                               |",
            "+--------------+----------------------------------------------------------------------------------+",
        ],
    );
    assert_output_contains(
        &output,
        &[
            r#"+--------------+------------------------ Recipe: "button" ----------------------------------------+"#,
            "| File(s)      | N/A                                                                              |",
            "| Dependencies | twig/html-extra:^3.12.0                                                          |",
            "|              | another/php-package:^2.0                                                         |",
            "|              | another-npm-package@^1.0.0                                                       |",
            "|              | another-importmap-package                                                        |",
            "+--------------+----------------------------------------------------------------------------------+",
        ],
    );
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows does not allow \"<\" and \">\" in file names"
)]
fn testShouldPrintTheStringsOfAKitLiterally() {
    let temp = tempfile::Builder::new()
        .prefix("ux_toolkit_test_")
        .tempdir()
        .unwrap();
    let kit_path = temp.path().to_str().unwrap();
    for (file, contents) in [
        (
            "manifest.json",
            r#"{"name": "kit", "description": "Kit", "license": "<comment>MIT</comment>", "homepage": "https://ux.symfony.com/"}"#,
        ),
        (
            "<info>notice/manifest.json",
            r#"{"type": "component", "name": "Notice", "copy-files": {"ui/": "templates/components/"}}"#,
        ),
        (
            "<info>notice/ui/<comment>Notice.html.twig",
            "<div>Notice</div>\n",
        ),
    ] {
        Filesystem::new()
            .dump_file(format!("{kit_path}/{file}").as_bytes(), contents.as_bytes())
            .unwrap();
    }

    let (status, output) = execute(kit_path.to_owned());

    assert_eq!(status, 0, "{output}");
    assert_output_contains(&output, &["License    <comment>MIT</comment>"]);
    assert_output_contains(&output, &["Recipe: \"<info>notice\""]);
    assert_output_contains(&output, &["ui/<comment>Notice.html.twig"]);
}
