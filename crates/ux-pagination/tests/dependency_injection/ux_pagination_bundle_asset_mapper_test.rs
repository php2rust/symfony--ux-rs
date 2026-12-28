//! Port of tests/DependencyInjection/UXPaginationBundleAssetMapperTest.php.
//!
//! Upstream: symfony/ux-pagination tests/DependencyInjection/UXPaginationBundleAssetMapperTest.php

use std::{env, process};

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_filesystem::Filesystem;
use symfony_ux_pagination::ux_pagination_bundle::{ASSETS_DIST, UxPaginationBundle};

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/dependency_injection");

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
    UxPaginationBundle::prepend(&mut container).unwrap();
    container.get_extension_config("framework")
}

/// `$config[0]['asset_mapper']['paths']`.
fn paths(config: &[Value]) -> PhpArray {
    config[0]
        .as_array()
        .and_then(|a| a.get(&Key::from("asset_mapper")))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::from("paths")))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn testPrependsPathsWithAssetMapperBundle() {
    let config = prepend(php_array![
        "FrameworkBundle" => bundle(DIR),
        "AssetMapperBundle" => bundle(DIR),
    ]);

    assert_eq!(1, config.len());
    // \dirname(__DIR__, 2).'/assets/dist'
    assert_eq!(
        format!("{}/assets/dist", env!("CARGO_MANIFEST_DIR")),
        ASSETS_DIST
    );
    assert!(
        Value::Array(php_array![
            "asset_mapper" => php_array![
                "paths" => php_array![ASSETS_DIST => "@symfony/ux-pagination"],
            ],
        ])
        .identical(&config[0])
    );
}

#[test]
fn testPrependsPathsWithLegacyFrameworkBundle() {
    let filesystem = Filesystem::new();
    let directory = env::temp_dir()
        .join(format!("pagination-framework-{}", process::id()))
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

    assert!(
        Value::from("@symfony/ux-pagination")
            .identical(&paths(&config).values().next().cloned().unwrap_or_default())
    );
}

#[rstest]
#[case::no_framework_bundle(PhpArray::new())]
#[case::no_asset_mapper_configuration(php_array!["FrameworkBundle" => bundle(DIR)])]
fn testDoesNotPrependWithoutAssetMapper(#[case] bundles: PhpArray) {
    assert_eq!(Vec::<Value>::new(), prepend(bundles));
}
