//! Port of tests/DependencyInjection/ChartjsExtensionAssetMapperTest.php.
//!
//! Upstream: symfony/ux-chartjs tests/DependencyInjection/ChartjsExtensionAssetMapperTest.php

use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, process};

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::extension::PrependExtensionInterface as _;
use symfony_filesystem::Filesystem;
use symfony_ux_chartjs::dependency_injection::chartjs_extension::ChartjsExtension;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// `['path' => $path]`.
fn path(path: &str) -> Value {
    Value::Array(php_array!["path" => path])
}

/// `prepend($bundles)`: the `framework` configs `prepend()` gives a
/// container with `kernel.bundles_metadata` set to `bundles`.
fn prepend(bundles: PhpArray) -> Vec<PhpArray> {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.bundles_metadata", bundles)
        .unwrap();
    ChartjsExtension::new().prepend(&mut container).unwrap();

    container.get_extension_config("framework")
}

/// `array_values($config[0]['asset_mapper']['paths'])[0]`.
fn first_path(config: &[PhpArray]) -> Value {
    let asset_mapper = config[0].get(&Key::from("asset_mapper")).unwrap();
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
        "FrameworkBundle" => path(DIR),
        "AssetMapperBundle" => path(DIR),
    ]);

    assert_eq!(1, config.len());
    assert_eq!(Value::from("@symfony/ux-chartjs"), first_path(&config));
}

#[rstest]
fn testPrependsPathsWithLegacyFrameworkBundle() {
    let filesystem = Filesystem::new();
    let directory = format!(
        "{}/chartjs-framework-{:012x}",
        env::temp_dir().to_string_lossy(),
        rand_suffix()
    );
    filesystem
        .dump_file(
            format!("{directory}/Resources/config/asset_mapper.php").as_bytes(),
            b"<?php",
        )
        .unwrap();

    let config = prepend(php_array!["FrameworkBundle" => path(&directory)]);
    filesystem.remove(&[directory.as_bytes()]).unwrap();

    assert_eq!(Value::from("@symfony/ux-chartjs"), first_path(&config));
}

/// `bin2hex(random_bytes(6))`: a new directory name for each run.
fn rand_suffix() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    u64::try_from(nanos % (1 << 48)).unwrap_or_default() ^ u64::from(process::id())
}

/// `provideUnavailableAssetMapper()`.
#[rstest]
#[case::no_framework_bundle(PhpArray::new())]
#[case::no_asset_mapper_configuration(php_array!["FrameworkBundle" => path(DIR)])]
fn testDoesNotPrependWithoutAssetMapper(#[case] bundles: PhpArray) {
    assert_eq!(Vec::<PhpArray>::new(), prepend(bundles));
}
