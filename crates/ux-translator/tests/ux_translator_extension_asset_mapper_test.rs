//! Port of tests/DependencyInjection/UxTranslatorExtensionAssetMapperTest.php.
//!
//! Upstream: symfony/ux-translator tests/DependencyInjection/UxTranslatorExtensionAssetMapperTest.php

use std::{env, process};

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::extension::PrependExtensionInterface;
use symfony_filesystem::Filesystem;
use symfony_ux_translator::dependency_injection::ux_translator_extension::UxTranslatorExtension;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/DependencyInjection");

/// `['path' => $path]`.
fn bundle(path: &str) -> Value {
    Value::Array(php_array!["path" => path])
}

/// `prepend($bundles, $uxTranslatorConfig)`: the `framework` configs
/// after the extension's `prepend()` on a container with
/// `kernel.bundles_metadata` `bundles` and the `ux_translator` config.
fn prepend(bundles: PhpArray, ux_translator_config: PhpArray) -> Vec<Value> {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.bundles_metadata", Value::Array(bundles))
        .unwrap();
    container.prepend_extension_config("ux_translator", ux_translator_config);
    PrependExtensionInterface::prepend(&UxTranslatorExtension::new(), &mut container).unwrap();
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

/// `array_values($config[0]['asset_mapper']['paths'])[0]`.
fn first_path(config: &[Value]) -> Value {
    paths(config).values().next().cloned().unwrap_or_default()
}

/// The bundles with `AssetMapperBundle`.
fn with_asset_mapper_bundle() -> PhpArray {
    php_array![
        "FrameworkBundle" => bundle(DIR),
        "AssetMapperBundle" => bundle(DIR),
    ]
}

#[test]
fn testPrependsPathsWithAssetMapperBundle() {
    let config = prepend(with_asset_mapper_bundle(), PhpArray::new());

    assert_eq!(
        (1, true),
        (
            config.len(),
            Value::from("@symfony/ux-translator").identical(&first_path(&config))
        )
    );
}

#[test]
fn testPrependsDumpDirectory() {
    let config = prepend(with_asset_mapper_bundle(), PhpArray::new());

    assert!(
        Value::from("var/translations").identical(
            &paths(&config)
                .get(&Key::from("%kernel.project_dir%/var/translations"))
                .cloned()
                .unwrap_or_default()
        )
    );
}

#[test]
fn testPrependsTheConfiguredDumpDirectory() {
    let config = prepend(
        with_asset_mapper_bundle(),
        php_array!["dump_directory" => "%kernel.project_dir%/assets/translations"],
    );

    let paths = paths(&config);
    assert_eq!(
        (true, false),
        (
            Value::from("var/translations").identical(
                &paths
                    .get(&Key::from("%kernel.project_dir%/assets/translations"))
                    .cloned()
                    .unwrap_or_default()
            ),
            paths.contains_key(&Key::from("%kernel.project_dir%/var/translations")),
        )
    );
}

#[test]
fn testPrependsPathsWithLegacyFrameworkBundle() {
    let filesystem = Filesystem::new();
    let directory = env::temp_dir()
        .join(format!("translator-framework-{}", process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    filesystem
        .dump_file(
            format!("{directory}/Resources/config/asset_mapper.php").as_bytes(),
            b"<?php",
        )
        .unwrap();

    let config = prepend(
        php_array!["FrameworkBundle" => bundle(&directory)],
        PhpArray::new(),
    );
    filesystem.remove(&[directory.as_bytes()]).unwrap();

    assert!(Value::from("@symfony/ux-translator").identical(&first_path(&config)));
}

#[rstest]
#[case::no_framework_bundle(PhpArray::new())]
#[case::no_asset_mapper_configuration(php_array!["FrameworkBundle" => bundle(DIR)])]
fn testDoesNotPrependWithoutAssetMapper(#[case] bundles: PhpArray) {
    assert_eq!(Vec::<Value>::new(), prepend(bundles, PhpArray::new()));
}
