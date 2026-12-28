//! Port of tests/UXMapBundleAssetMapperTest.php.
//!
//! Upstream: symfony/ux-map tests/UXMapBundleAssetMapperTest.php

use std::{env, process};

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_filesystem::Filesystem;
use symfony_ux_map::ux_map_bundle::UxMapBundle;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// `['path' => $path]`.
fn bundle(path: &str) -> Value {
    Value::Array(php_array!["path" => path])
}

/// `prepend($bundles)`: the `framework` configs after the bundle's
/// `prependExtension()` on a container with `kernel.bundles_metadata`
/// `bundles`.
fn prepend(bundles: PhpArray) -> Vec<Value> {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.bundles_metadata", Value::Array(bundles))
        .unwrap();
    UxMapBundle::prepend(&mut container).unwrap();
    container.get_extension_config("framework")
}

/// `assertContains('@symfony/ux-map', $config[0]['asset_mapper']['paths'])`.
fn contains_map_path(config: &[Value]) -> bool {
    config[0]
        .as_array()
        .and_then(|a| a.get(&Key::from("asset_mapper")))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::from("paths")))
        .and_then(Value::as_array)
        .is_some_and(|paths| {
            paths
                .values()
                .any(|path| Value::from("@symfony/ux-map").identical(path))
        })
}

#[test]
fn testPrependsPathsWithAssetMapperBundle() {
    let config = prepend(php_array![
        "FrameworkBundle" => bundle(DIR),
        "AssetMapperBundle" => bundle(DIR),
    ]);

    assert_eq!(1, config.len());
    assert!(contains_map_path(&config));
}

#[test]
fn testPrependsPathsWithLegacyFrameworkBundle() {
    let filesystem = Filesystem::new();
    let directory = env::temp_dir()
        .join(format!("map-framework-{}", process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    filesystem
        .dump_file(
            format!("{directory}/Resources/config/asset_mapper.php").as_bytes(),
            b"<?php",
        )
        .unwrap();

    let config = prepend(php_array!["FrameworkBundle" => bundle(&directory)]);
    filesystem.remove(&[directory.as_bytes()]).unwrap();

    assert!(contains_map_path(&config));
}

#[rstest]
#[case::no_framework_bundle(PhpArray::new())]
#[case::no_asset_mapper_configuration(php_array!["FrameworkBundle" => bundle(DIR)])]
fn testDoesNotPrependWithoutAssetMapper(#[case] bundles: PhpArray) {
    assert_eq!(Vec::<Value>::new(), prepend(bundles));
}
