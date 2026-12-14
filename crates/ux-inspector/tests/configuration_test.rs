//! Port of tests/DependencyInjection/ConfigurationTest.php.
//!
//! Upstream: symfony/ux-inspector tests/DependencyInjection/ConfigurationTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_ux_inspector::event_listener::inject_inspector_listener::CLASS as INJECT_INSPECTOR_LISTENER;

use crate::support::{INVALID_CONFIGURATION_EXCEPTION, try_build};

/// `InvalidTypeException::class`, a subclass of
/// `InvalidConfigurationException`.
const INVALID_TYPE_EXCEPTION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidTypeException";

/// `buildContainer($config)`.
fn build_container(config: PhpArray) -> ContainerBuilder {
    try_build(config, true, true).unwrap()
}

#[rstest]
#[case::testDefaultConfiguration(PhpArray::new())]
#[case::testCustomEnabledValue(php_array!["enabled" => false])]
#[case::testCustomExcludePathsValues(php_array![
    "exclude_paths" => PhpArray::list([Value::from("/api"), Value::from("/admin")]),
])]
#[case::testCustomIgnoreSelectorsValues(php_array![
    "ignore_selectors" => PhpArray::list([Value::from(".no-inspect"), Value::from("[data-skip]")]),
])]
fn testRegistersListener(#[case] config: PhpArray) {
    let container = build_container(config);

    assert!(container.has_definition(INJECT_INSPECTOR_LISTENER));
}

#[rstest]
#[case::testThemeSettingIsNotSupported(php_array!["theme" => "light"])]
#[case::testPullTabMustBeBoolean(php_array!["pull_tab" => "hidden"])]
fn testInvalidConfiguration(#[case] config: PhpArray) {
    let error = try_build(config, true, true).unwrap_err();

    // expectException() also takes a subclass: InvalidTypeException.
    assert!(
        [INVALID_CONFIGURATION_EXCEPTION, INVALID_TYPE_EXCEPTION].contains(&error.class().as_str()),
        "{}",
        error.class()
    );
}
