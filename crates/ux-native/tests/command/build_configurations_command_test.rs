//! Port of `Command\BuildConfigurationsCommandTest`: the command on a
//! configuration builder.
//!
//! Upstream: symfony/ux-native tests/Command/BuildConfigurationsCommandTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the builder is shared (Arc), as PHP shares objects"
)]

use std::path::PathBuf;
use std::sync::Arc;

use php_value::{PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_ux_native::command::build_configurations_command::BuildConfigurationsCommand;
use symfony_ux_native::{Configuration, ConfigurationBuilder, Rule};
use tempfile::TempDir;

/// `setUp()` / `tearDown()`: a new output directory, removed when the
/// test ends.
struct OutputDir {
    _root: TempDir,
    path: PathBuf,
}

#[fixture]
fn output_dir() -> OutputDir {
    let root = tempfile::tempdir().expect("temporary directory");
    let path = root.path().join("ux_native_build_test");
    OutputDir { _root: root, path }
}

/// `new CommandTester(new BuildConfigurationsCommand($builder))`,
/// `execute([])`: the status code and the display.
fn execute(builder: Arc<ConfigurationBuilder>) -> (i64, String) {
    let command = BuildConfigurationsCommand::command(builder).expect("command");
    let mut command_tester = CommandTester::new(command);
    let status = command_tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .expect("execute");
    (status, command_tester.get_display(false).expect("display"))
}

#[rstest]
fn testExecuteCallsBuildAndReturnsSuccess(output_dir: OutputDir) {
    let builder = Arc::new(ConfigurationBuilder::new(
        output_dir.path.to_string_lossy().into_owned(),
    ));
    builder.add(
        "/config/test.json",
        Arc::new(Configuration::new(
            Some(php_array!["debug" => true]),
            Some(vec![Rule::new(
                Some(php_array![".*"]),
                Some(php_array!["context" => "default"]),
            )]),
        )),
    );

    let (status, display) = execute(builder);

    assert_eq!(0, status, "{display}");
    assert!(output_dir.path.join("config/test.json").is_file());
    assert!(display.contains("built successfully"), "{display}");
}

#[rstest]
fn testExecuteWithNoConfigurations(output_dir: OutputDir) {
    let builder = Arc::new(ConfigurationBuilder::new(
        output_dir.path.to_string_lossy().into_owned(),
    ));

    let (status, display) = execute(builder);

    assert_eq!(0, status, "{display}");
    assert!(display.contains("built successfully"), "{display}");
}
