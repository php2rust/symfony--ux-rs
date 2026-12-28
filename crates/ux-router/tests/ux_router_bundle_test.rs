//! Port of tests/UXRouterBundleTest.php.
//!
//! Upstream: symfony/ux-router tests/UXRouterBundleTest.php

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::Processor;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::kernel::{BundleInterface as _, KernelInterface as _};
use symfony_ux_router::ux_router_bundle::UxRouterBundle;

use crate::test_kernel::{ROOT, Use, Which, kernel};

#[rstest]
#[case::empty(Which::Empty)]
#[case::framework(Which::Framework)]
fn testBootKernel(#[case] which: Which) {
    let kernel = kernel(which, Use::Boot);
    kernel.boot().unwrap();
    assert!(
        kernel
            .get_bundles()
            .iter()
            .any(|(name, _)| name == "UXRouterBundle")
    );
}

/// `processConfiguration($configs)`.
fn process_configuration(configs: &PhpArray) -> PhpArray {
    let container = ContainerBuilder::new();
    let configuration = UxRouterBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
        .get_configuration(&[], &container)
        .unwrap();
    Processor::new()
        .process_configuration(configuration.as_ref(), configs)
        .unwrap()
}

#[test]
fn testDefaultConfiguration() {
    let config = Value::Array(process_configuration(&PhpArray::new()));
    assert!(
        Value::Array(php_array![
            "dump_directory" => "%kernel.project_dir%/var/routes",
            "dump_typescript" => true,
            "routes" => PhpArray::new(),
        ])
        .identical(&config)
    );
}

#[test]
fn testRoutesAsString() {
    let config = process_configuration(&php_array![php_array!["routes" => "app_*"]]);
    assert!(
        Value::Array(php_array!["app_*"]).identical(
            &config
                .get(&Key::from("routes"))
                .cloned()
                .unwrap_or_default()
        )
    );
}

#[test]
fn testRoutesAsList() {
    let config = process_configuration(&php_array![
        php_array!["routes" => php_array!["app_*", "!app_admin_*"]]
    ]);
    assert!(
        Value::Array(php_array!["app_*", "!app_admin_*"]).identical(
            &config
                .get(&Key::from("routes"))
                .cloned()
                .unwrap_or_default()
        )
    );
}

/// A container with the parameters upstream's tests set, after the
/// extension's `load([$config])`.
fn load(debug: bool, config: PhpArray) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.environment", Value::from("test"))
        .unwrap();
    container
        .set_parameter("kernel.build_dir", Value::from(format!("{}/build", *ROOT)))
        .unwrap();
    container
        .set_parameter("kernel.debug", Value::Bool(debug))
        .unwrap();
    UxRouterBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
        .load(&[Value::from(config)], &mut container)
        .unwrap();
    container
}

#[rstest]
#[case::with_data_set_0(true)]
#[case::with_data_set_1(false)]
fn testRefreshListenerIsRegisteredInDebugOnly(#[case] debug: bool) {
    let container = load(debug, php_array!["routes" => php_array!["app_*"]]);

    assert_eq!(
        debug,
        container.has_definition("ux.router.event_listener.refresh_routes")
    );
}

#[test]
fn testRefreshListenerReceivesTheConfiguration() {
    let container = load(
        true,
        php_array!["routes" => php_array!["app_*"], "dump_typescript" => false],
    );

    let arguments = container
        .get_definition("ux.router.event_listener.refresh_routes")
        .unwrap()
        .arguments();
    let slice: PhpArray = PhpArray::list(arguments.values().skip(4).cloned());
    assert!(
        Value::Array(php_array![
            "%kernel.project_dir%/var/routes",
            false,
            php_array!["app_*"],
            "%kernel.default_locale%",
        ])
        .identical(&Value::Array(slice))
    );
}
