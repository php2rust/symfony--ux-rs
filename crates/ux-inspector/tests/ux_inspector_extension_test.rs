//! Port of tests/DependencyInjection/UXInspectorExtensionTest.php.
//!
//! The PHP test install has no `StimulusBundle`, `LiveComponentBundle` or
//! `TurboBundle`, so `class_exists()` is false for all three in
//! `testListenerReceivesConfigArguments`, as it is in the container's
//! class registry here.
//!
//! Upstream: symfony/ux-inspector tests/DependencyInjection/UXInspectorExtensionTest.php

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_ux_inspector::controller::inspector_controller::CLASS as INSPECTOR_CONTROLLER;
use symfony_ux_inspector::event_listener::inject_inspector_listener::CLASS as INJECT_INSPECTOR_LISTENER;
use symfony_ux_inspector::routing::inspector_route_loader::CLASS as INSPECTOR_ROUTE_LOADER;
use symfony_ux_inspector::ux_inspector_bundle::UxInspectorBundle;

use crate::support::{definition, try_build};

/// `AbstractBundle::class` of http-kernel.
const ABSTRACT_BUNDLE: &str = "Symfony\\Component\\HttpKernel\\Bundle\\AbstractBundle";

/// `createContainer($config, $debug)`.
fn create_container(config: PhpArray, debug: bool) -> ContainerBuilder {
    try_build(config, debug, false).unwrap()
}

/// `getDefinition(InjectInspectorListener::class)->getArgument($name)`.
fn listener_argument(config: PhpArray, debug: bool, name: &str) -> Value {
    definition(&create_container(config, debug), INJECT_INSPECTOR_LISTENER)
        .argument(name)
        .unwrap()
}

/// `$definition->getArgument('$config')[$key]`.
fn config_entry(config: PhpArray, debug: bool, key: &str) -> Value {
    let Value::Array(config) = listener_argument(config, debug, "$config") else {
        panic!("$config is not an array");
    };
    config.get(&Key::from(key)).cloned().unwrap()
}

/// A PHP list of strings.
fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

#[test]
fn testRegistersListenerService() {
    let container = create_container(PhpArray::new(), true);

    assert!(container.has_definition(INJECT_INSPECTOR_LISTENER));
}

#[test]
fn testListenerIsConfiguredWithDefaults() {
    let container = create_container(PhpArray::new(), true);

    assert!(container.get_definition(INJECT_INSPECTOR_LISTENER).is_ok());
}

#[test]
fn testDisabledConfig() {
    let container = create_container(php_array!["enabled" => false], true);

    assert!(container.has_definition(INJECT_INSPECTOR_LISTENER));
}

#[test]
fn testExcludePathsDefault() {
    assert_eq!(
        list(&["/_profiler", "/_wdt", "/_error", "/_fragment"]),
        listener_argument(PhpArray::new(), true, "$excludePaths")
    );
}

#[test]
fn testCustomExcludePaths() {
    let config = php_array!["exclude_paths" => list(&["/_profiler", "/api"])];

    assert_eq!(
        list(&["/_profiler", "/api"]),
        listener_argument(config, true, "$excludePaths")
    );
}

#[test]
fn testIgnoreSelectorsDefault() {
    assert_eq!(
        Value::Array(PhpArray::new()),
        config_entry(PhpArray::new(), true, "ignore_selectors")
    );
}

#[test]
fn testPullTabIsVisibleByDefault() {
    assert_eq!(
        Value::Bool(true),
        config_entry(PhpArray::new(), true, "pull_tab")
    );
}

#[rstest]
#[case::pull_tab("$config", Value::Bool(false))]
#[case::enabled("$enabled", Value::Bool(true))]
fn testPullTabCanBeHiddenWithoutDisablingInspector(#[case] name: &str, #[case] expected: Value) {
    let actual = if name == "$config" {
        config_entry(php_array!["pull_tab" => false], true, "pull_tab")
    } else {
        listener_argument(php_array!["pull_tab" => false], true, name)
    };

    assert_eq!(expected, actual);
}

#[test]
fn testCustomIgnoreSelectors() {
    let config = php_array!["ignore_selectors" => list(&[".no-inspect", "[data-no-inspect]"])];

    assert_eq!(
        list(&[".no-inspect", "[data-no-inspect]"]),
        config_entry(config, true, "ignore_selectors")
    );
}

#[test]
fn testBundlePath() {
    // `\dirname(__DIR__, 2)` is the package in the vendor directory.
    assert_eq!(
        "vendor://symfony/ux-inspector",
        UxInspectorBundle::bundle().get_path()
    );
}

#[test]
fn testBundleExtendsAbstractBundle() {
    assert!(UxInspectorBundle::bundle().instance_of(ABSTRACT_BUNDLE));
}

#[test]
fn testContainerExtensionAlias() {
    let extension = UxInspectorBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap();

    assert_eq!("ux_inspector", extension.get_alias());
}

#[rstest]
#[case::default(PhpArray::new(), true, true)]
#[case::no_debug(PhpArray::new(), false, false)]
#[case::disabled(php_array!["enabled" => false], true, false)]
fn testRegistersAssetControllerOnlyWhenEnabled(
    #[case] config: PhpArray,
    #[case] debug: bool,
    #[case] expected: bool,
) {
    assert_eq!(
        expected,
        create_container(config, debug).has_definition(INSPECTOR_CONTROLLER)
    );
}

#[test]
fn testDisablesRouteLoaderWithDebug() {
    let container = create_container(PhpArray::new(), false);

    assert_eq!(
        Value::Bool(false),
        definition(&container, INSPECTOR_ROUTE_LOADER)
            .argument("$enabled")
            .unwrap()
    );
}

#[rstest]
#[case::testListenerDisabledWhenKernelDebugIsFalse(true, false, false)]
#[case::testListenerEnabledWhenKernelDebugIsTrue(true, true, true)]
#[case::testListenerDisabledWhenConfigDisabledEvenWithDebug(false, true, false)]
fn testListenerEnabled(#[case] enabled: bool, #[case] debug: bool, #[case] expected: bool) {
    assert_eq!(
        Value::Bool(expected),
        listener_argument(php_array!["enabled" => enabled], debug, "$enabled")
    );
}

#[rstest]
#[case::no_theme("theme", None)]
#[case::ignore_selectors("ignore_selectors", Some(list(&[".skip-me"])))]
#[case::packages("packages", Some(Value::Array(php_array![
    "stimulus" => false,
    "livecomponent" => false,
    "turbo" => false,
])))]
fn testListenerReceivesConfigArguments(#[case] key: &str, #[case] expected: Option<Value>) {
    let Value::Array(config) = listener_argument(
        php_array!["ignore_selectors" => list(&[".skip-me"])],
        true,
        "$config",
    ) else {
        panic!("$config is not an array");
    };

    assert_eq!(expected.as_ref(), config.get(&Key::from(key)));
}
