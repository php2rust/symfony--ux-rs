//! Port of `ConfigurationBuilderTest`: the configurations by URL path and
//! the JSON files `build()` writes.
//!
//! Upstream: symfony/ux-native tests/ConfigurationBuilderTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the builder shares its configurations (Arc), as PHP shares objects"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use php_value::php_array;
use rstest::{fixture, rstest};
use symfony_ux_native::{Configuration, ConfigurationBuilder, Rule};
use tempfile::TempDir;

/// `setUp()` / `tearDown()`: a new output directory, removed when the
/// test ends.
struct OutputDir {
    _root: TempDir,
    path: PathBuf,
}

impl OutputDir {
    fn path(&self) -> &Path {
        &self.path
    }

    fn builder(&self) -> ConfigurationBuilder {
        ConfigurationBuilder::new(self.path.to_string_lossy().into_owned())
    }
}

#[fixture]
fn output_dir() -> OutputDir {
    let root = tempfile::tempdir().expect("temporary directory");
    let path = root.path().join("ux_native_test");
    OutputDir { _root: root, path }
}

#[rstest]
fn testAddAndHas(output_dir: OutputDir) {
    let builder = output_dir.builder();
    let configuration = Arc::new(Configuration::new(
        Some(php_array!["use_local_db" => true]),
        None,
    ));

    assert!(!builder.has("/config/ios_v1.json"));
    builder.add("/config/ios_v1.json", configuration);
    assert!(builder.has("/config/ios_v1.json"));
}

#[rstest]
fn testHasReturnsFalseForUnknownPath(output_dir: OutputDir) {
    let builder = output_dir.builder();

    assert!(!builder.has("/config/unknown.json"));
}

#[rstest]
fn testGet(output_dir: OutputDir) {
    let builder = output_dir.builder();
    let configuration = Arc::new(Configuration::new(
        Some(php_array!["use_local_db" => true]),
        None,
    ));
    builder.add("/config/ios_v1.json", Arc::clone(&configuration));

    let result = builder.get("/config/ios_v1.json").expect("configuration");

    assert!(Arc::ptr_eq(&configuration, &result));
}

#[rstest]
fn testGetThrowsExceptionForUnknownPath(output_dir: OutputDir) {
    let builder = output_dir.builder();

    let error = builder
        .get("/config/unknown.json")
        .expect_err("FileNotFoundException");

    assert_eq!(
        "Symfony\\Component\\HttpFoundation\\File\\Exception\\FileNotFoundException",
        error.class
    );
    assert!(
        error
            .message
            .contains("Configuration not found for path: \"/config/unknown.json\"."),
        "{}",
        error.message
    );
}

#[rstest]
fn testBuild(output_dir: OutputDir) {
    let builder = output_dir.builder();
    builder.add(
        "/config/ios_v1.json",
        Arc::new(Configuration::new(
            Some(php_array!["use_local_db" => true]),
            Some(vec![Rule::new(
                Some(php_array![".*"]),
                Some(php_array!["context" => "default"]),
            )]),
        )),
    );
    builder.add(
        "/config/android_v1.json",
        Arc::new(Configuration::new(
            Some(php_array!["use_local_db" => false]),
            None,
        )),
    );

    builder.build().expect("build");

    assert!(output_dir.path().join("config/ios_v1.json").is_file());
    assert!(output_dir.path().join("config/android_v1.json").is_file());
}

#[rstest]
fn testBuildEncodesJsonCorrectly(output_dir: OutputDir) {
    let builder = output_dir.builder();
    builder.add(
        "/config/ios_v1.json",
        Arc::new(Configuration::new(
            Some(php_array!["url" => "https://example.com/path", "label" => "été"]),
            Some(vec![Rule::new(
                Some(php_array![".*"]),
                Some(php_array!["context" => "default"]),
            )]),
        )),
    );

    builder.build().expect("build");

    assert_eq!(
        r#"{
    "settings": {
        "url": "https://example.com/path",
        "label": "été"
    },
    "rules": [
        {
            "patterns": [
                ".*"
            ],
            "properties": {
                "context": "default"
            }
        }
    ]
}"#,
        fs::read_to_string(output_dir.path().join("config/ios_v1.json"))
            .expect("the configuration file")
    );
}
