//! Port of `AutocompleteExtensionAssetMapperTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/DependencyInjection/AutocompleteExtensionAssetMapperTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container takes its class registry as Arc"
)]

use std::sync::Arc;
use std::{env, process};

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::extension::PrependExtensionInterface;
use symfony_filesystem::Filesystem;
use symfony_ux_autocomplete::dependency_injection::autocomplete_extension::AutocompleteExtension;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/DependencyInjection");

/// `['path' => $path]`.
fn bundle(path: &str) -> Value {
    Value::Array(php_array!["path" => path])
}

/// `prepend($bundles)`: the `framework` configs after the extension's
/// `prepend()` on a container with `kernel.bundles_metadata` `bundles`.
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
    container
        .set_parameter("kernel.bundles", Value::Array(PhpArray::new()))
        .unwrap();
    PrependExtensionInterface::prepend(&AutocompleteExtension::new(), &mut container).unwrap();
    container.get_extension_config("framework")
}

/// `array_values($config[0]['asset_mapper']['paths'])[0]`.
fn first_path(config: &[Value]) -> Value {
    config[0]
        .as_array()
        .and_then(|a| a.get(&Key::from("asset_mapper")))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::from("paths")))
        .and_then(Value::as_array)
        .and_then(|paths| paths.values().next().cloned())
        .unwrap_or_default()
}

#[test]
fn testPrependsPathsWithAssetMapperBundle() {
    let config = prepend(php_array![
        "FrameworkBundle" => bundle(DIR),
        "AssetMapperBundle" => bundle(DIR),
    ]);

    assert_eq!(
        (1, true),
        (
            config.len(),
            Value::from("@symfony/ux-autocomplete").identical(&first_path(&config))
        )
    );
}

#[test]
fn testPrependsPathsWithLegacyFrameworkBundle() {
    let filesystem = Filesystem::new();
    let directory = env::temp_dir()
        .join(format!("autocomplete-framework-{}", process::id()))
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

    assert!(Value::from("@symfony/ux-autocomplete").identical(&first_path(&config)));
}

#[rstest]
#[case::no_framework_bundle(PhpArray::new())]
#[case::no_asset_mapper_configuration(php_array!["FrameworkBundle" => bundle(DIR)])]
fn testDoesNotPrependWithoutAssetMapper(#[case] bundles: PhpArray) {
    assert_eq!(Vec::<Value>::new(), prepend(bundles));
}
