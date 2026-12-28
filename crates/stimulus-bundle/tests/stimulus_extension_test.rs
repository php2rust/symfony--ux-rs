//! Port of tests/DependencyInjection/StimulusExtensionTest.php.
//!
//! Upstream: symfony/stimulus-bundle tests/DependencyInjection/StimulusExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container takes its class registry as Arc"
)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::extension::PrependExtensionInterface;
use symfony_stimulus_bundle::dependency_injection::stimulus_extension::StimulusExtension;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// `prepend($bundles)`: the `framework` configurations the extension
/// prepends.
fn prepend(bundles: PhpArray) -> Vec<Value> {
    let mut container = ContainerBuilder::new();
    // The PHP test runs with symfony/asset-mapper installed:
    // interface_exists(AssetMapperInterface::class) is true.
    let mut registry = (*container.class_registry()).clone();
    registry.add_class(ClassMetadata::interface(
        "Symfony\\Component\\AssetMapper\\AssetMapperInterface",
    ));
    container.set_class_registry(Arc::new(registry));
    container
        .set_parameter("kernel.bundles_metadata", Value::Array(bundles))
        .unwrap();
    StimulusExtension::new().prepend(&mut container).unwrap();

    container.get_extension_config("framework")
}

/// `array_values($config[0]['asset_mapper']['paths'])[0]`.
fn first_path(config: &[Value]) -> Value {
    let asset_mapper = config[0]
        .as_array()
        .and_then(|a| a.get(&Key::from("asset_mapper")))
        .unwrap();
    let paths = asset_mapper
        .as_array()
        .unwrap()
        .get(&Key::from("paths"))
        .unwrap();
    paths.as_array().unwrap().values().next().unwrap().clone()
}

#[rstest]
fn testPrependsPathsWithAssetMapperBundle() {
    let config = prepend(php_array![
        "FrameworkBundle" => php_array!["path" => DIR],
        "AssetMapperBundle" => php_array!["path" => DIR],
    ]);

    assert_eq!(1, config.len());
    assert_eq!(Value::from("@symfony/stimulus-bundle"), first_path(&config));
}

#[rstest]
fn testPrependsPathsWithLegacyFrameworkBundle() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory: PathBuf =
        env::temp_dir().join(format!("stimulus-framework-{}-{nanos:x}", process::id()));
    let config_dir = directory.join("Resources/config");
    fs::create_dir_all(&config_dir).unwrap();
    fs::write(config_dir.join("asset_mapper.php"), "<?php").unwrap();

    let config = prepend(php_array![
        "FrameworkBundle" => php_array!["path" => directory.to_str().unwrap()],
    ]);
    let path = first_path(&config);
    fs::remove_dir_all(&directory).unwrap();

    assert_eq!(Value::from("@symfony/stimulus-bundle"), path);
}

#[rstest]
#[case::no_framework_bundle(PhpArray::new())]
#[case::no_asset_mapper_configuration(php_array!["FrameworkBundle" => php_array!["path" => DIR]])]
fn testDoesNotPrependWithoutAssetMapper(#[case] bundles: PhpArray) {
    assert_eq!(Vec::<Value>::new(), prepend(bundles));
}
