//! Port of `Symfony\UX\Css\Tests\Integration\ReferenceFileTest`.
//!
//! Upstream: symfony/ux-css tests/Integration/ReferenceFileTest.php

use std::fs;
use std::path::Path;
#[expect(clippy::disallowed_types, reason = "the validator shares its engine")]
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use php_value::{Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_ux_css::dependency_injection::compiler::reference_dump_pass::ReferenceDumpPass;
use symfony_ux_css::dependency_injection::panda_config_converter;
use symfony_ux_css::dependency_injection::service_objects::{ENGINE, STYLE_VALIDATOR};
use symfony_ux_css::engine::Engine;
use symfony_ux_css::reference::ReferenceDumper;
use symfony_ux_css::validation::StyleValidator;

use super::assert_contains;
use super::test_kernel::{App, Options, Project};
use crate::json;

/// `self::CONFIG`.
const CONFIG: &str = r##"{"tokens": {"colors": {"red": "#f00"}, "spacing": {"md": "1rem"}}}"##;

/// The config of the tests that change it.
const CHANGED_CONFIG: &str =
    r##"{"tokens": {"colors": {"red": "#f00", "teal": "#0ff"}, "spacing": {"md": "1rem"}}}"##;

/// `setUp()`.
fn project() -> Project {
    Project::new(&["config", "templates"])
}

/// `referencePath()`.
fn reference_path(project: &Project) -> String {
    format!("{}/config/reference_css.php", project.dir)
}

fn read_reference(project: &Project) -> String {
    fs::read_to_string(reference_path(project)).unwrap()
}

/// `bootKernel()`.
fn boot(project: &Project, debug: bool, config: &str) {
    App::boot(Options {
        config: json(config),
        debug,
        project_dir: Some(project.dir.clone()),
        ..Options::default()
    })
    .unwrap();
}

/// `expectedReference()`.
#[expect(clippy::disallowed_types, reason = "the validator shares its engine")]
fn expected_reference(config: &str) -> String {
    let project = panda_config_converter::convert(&json(config)).unwrap();
    let engine = Arc::new(Engine::from_project_config(&project));
    ReferenceDumper::new(&StyleValidator::new(engine))
        .dump()
        .unwrap()
}

/// `new ReferenceDumpPass()->process($this->containerBuilder($config))`.
fn process(project: &Project, config: &str) {
    let mut container = ContainerBuilder::new();
    let project_config = panda_config_converter::convert(&json(config)).unwrap();
    container
        .register("ux_css.engine", Some(ENGINE))
        .unwrap()
        .set_arguments(php_array![project_config]);
    container
        .register("ux_css.validator", Some(STYLE_VALIDATOR))
        .unwrap()
        .set_arguments(php_array![Value::Null, true, true]);
    for (name, value) in [
        ("kernel.project_dir", project.dir.clone()),
        ("kernel.build_dir", format!("{}/build", project.dir)),
    ] {
        container.set_parameter(name, Value::from(value)).unwrap();
    }
    ReferenceDumpPass.process(&mut container).unwrap();
}

fn set_modified(path: &str, time: SystemTime) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

/// `replaceReferenceWithADecoy()`: keeps the size and the modification time
/// of the reference, so that only a skipped generation leaves it in place.
fn replace_reference_with_a_decoy(project: &Project) -> String {
    let path = reference_path(project);
    let metadata = fs::metadata(&path).unwrap();
    let decoy = "x".repeat(usize::try_from(metadata.len()).unwrap());
    fs::write(&path, &decoy).unwrap();
    set_modified(&path, metadata.modified().unwrap());
    decoy
}

#[test]
fn testTheReferenceIsWrittenInDebug() {
    let project = project();
    boot(&project, true, CONFIG);
    assert_eq!(expected_reference(CONFIG), read_reference(&project));
}

#[test]
fn testNoReferenceIsWrittenOutsideOfDebug() {
    let project = project();
    boot(&project, false, CONFIG);
    assert!(!Path::new(&reference_path(&project)).exists());
}

#[test]
fn testAnUnchangedConfigLeavesTheFileAlone() {
    let project = project();
    boot(&project, true, CONFIG);
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    set_modified(&reference_path(&project), time);
    boot(&project, true, CONFIG);
    let metadata = fs::metadata(reference_path(&project)).unwrap();
    assert_eq!(time, metadata.modified().unwrap());
}

#[test]
fn testAChangedConfigRewritesTheFile() {
    let project = project();
    boot(&project, true, CONFIG);
    boot(&project, true, CHANGED_CONFIG);
    assert_contains("'teal'", &read_reference(&project));
}

#[test]
fn testAMissingConfigDirectoryIsLeftAlone() {
    let project = project();
    let config_dir = format!("{}/config", project.dir);
    fs::remove_dir(&config_dir).unwrap();
    boot(&project, true, CONFIG);
    assert!(!Path::new(&config_dir).exists());
}

/// Upstream's group `not-root`: the superuser can write in any directory.
#[cfg(unix)]
#[test]
fn testAReadOnlyConfigDirectoryIsLeftAlone() {
    use std::os::unix::fs::PermissionsExt as _;

    let project = project();
    let config_dir = format!("{}/config", project.dir);
    let set_mode = |mode| {
        fs::set_permissions(&config_dir, fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o555);
    let probe = format!("{config_dir}/probe");
    if fs::write(&probe, "").is_ok() {
        fs::remove_file(probe).unwrap();
        return;
    }
    boot(&project, true, CONFIG);
    set_mode(0o755);
    assert!(!Path::new(&reference_path(&project)).exists());
}

#[test]
fn testASecondContainerBuildDoesNotGenerateTheReferenceAgain() {
    let project = project();
    process(&project, CONFIG);
    let decoy = replace_reference_with_a_decoy(&project);
    process(&project, CONFIG);
    assert_eq!(decoy, read_reference(&project));
}

#[test]
fn testADeletedReferenceIsGeneratedAgain() {
    let project = project();
    process(&project, CONFIG);
    fs::remove_file(reference_path(&project)).unwrap();
    process(&project, CONFIG);
    assert_eq!(expected_reference(CONFIG), read_reference(&project));
}

#[test]
fn testAChangedConfigGeneratesTheReferenceAgain() {
    let project = project();
    process(&project, CONFIG);
    replace_reference_with_a_decoy(&project);
    process(&project, CHANGED_CONFIG);
    assert_contains("'teal'", &read_reference(&project));
}
