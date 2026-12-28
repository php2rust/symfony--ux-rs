//! Port of tests/UXIconsBundleTest.php.
//!
//! symfony-rs's config has `stringPrototype()`, so the two `aliases`
//! cases that need it are ported.
//!
//! Upstream: symfony/ux-icons tests/UXIconsBundleTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::Processor;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_ux_icons::dependency_injection::ux_icons_extension::UXIconsExtension;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// `IconFinderInterface::class`.
const ICON_FINDER_INTERFACE: &str = "Symfony\\UX\\Icons\\IconFinderInterface";

/// `$processor->processConfiguration(new UXIconsExtension(), [$config])`.
fn process(config: PhpArray) -> Result<PhpArray, symfony_config::Error> {
    Processor::new().process_configuration(
        &UXIconsExtension::new(),
        &PhpArray::list([Value::Array(config)]),
    )
}

/// Expects an `InvalidConfigurationException` with `expected_message`.
fn assert_invalid(config: PhpArray, expected_message: &str) {
    let error = process(config).unwrap_err();
    assert!(error.class().is_invalid_configuration());
    assert!(
        String::from_utf8_lossy(error.get_message()).contains(expected_message),
        "{}",
        String::from_utf8_lossy(error.get_message())
    );
}

#[rstest]
#[case::string(
    Value::from(""),
    "Invalid type for path \"ux_icons.aliases\". Expected \"array\", but got \"string\""
)]
#[case::int(
    Value::Int(123),
    "Invalid type for path \"ux_icons.aliases\". Expected \"array\", but got \"int"
)]
#[case::bool(
    Value::Bool(false),
    "Invalid type for path \"ux_icons.aliases\". Expected \"array\", but got \"bool\""
)]
#[case::list_of_ints(
    Value::Array(PhpArray::list([Value::Int(1), Value::Int(2), Value::Int(3)])),
    "Invalid type for path \"ux_icons.aliases.0\". Expected \"string\", but got \"int\""
)]
#[case::int_value(
    Value::Array(php_array!["foo" => 123]),
    "Invalid type for path \"ux_icons.aliases.foo\". Expected \"string\", but got \"int\""
)]
fn testInvalidAliasConfiguration(#[case] value: Value, #[case] expected_message: &str) {
    assert_invalid(php_array!["aliases" => value], expected_message);
}

#[rstest]
#[case::empty(PhpArray::new())]
#[case::alias(php_array!["foo" => "bar"])]
fn testValidAliasConfiguration(#[case] value: PhpArray) {
    let processed_config = process(php_array!["aliases" => value.clone()]).unwrap();

    assert_eq!(
        Some(&Value::Array(value)),
        processed_config.get(&"aliases".into())
    );
}

#[rstest]
#[case::string(
    Value::from(""),
    "Invalid type for path \"ux_icons.default_icon_attributes\". Expected \"array\", but got \"string\""
)]
#[case::int(
    Value::Int(123),
    "Invalid type for path \"ux_icons.default_icon_attributes\". Expected \"array\", but got \"int\""
)]
#[case::bool(
    Value::Bool(false),
    "Invalid type for path \"ux_icons.default_icon_attributes\". Expected \"array\", but got \"bool\""
)]
fn testInvalidIconAttributeConfiguration(#[case] value: Value, #[case] expected_message: &str) {
    assert_invalid(
        php_array!["default_icon_attributes" => value],
        expected_message,
    );
}

/// `buildContainer($config)`.
fn build_container(config: PhpArray) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.bundles", PhpArray::new())
        .unwrap();
    container.set_parameter("kernel.project_dir", DIR).unwrap();

    UXIconsExtension::new()
        .load(&[Value::from(config)], &mut container)
        .unwrap();

    container
}

#[rstest]
fn testAutoLockDefaultsToFalse() {
    let config = process(PhpArray::new()).unwrap();

    let iconify = config
        .get(&"iconify".into())
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(Some(&Value::Bool(false)), iconify.get(&"auto_lock".into()));
}

#[rstest]
fn testAutoLockRegistryIsWiredWhenEnabled() {
    let container = build_container(php_array!["iconify" => php_array!["auto_lock" => true]]);

    assert!(container.has_definition(".ux_icons.auto_lock_icon_registry"));
    let auto_lock = container
        .get_definition(".ux_icons.auto_lock_icon_registry")
        .unwrap();
    assert!(auto_lock.has_tag("ux_icons.registry"));
    assert_eq!(
        PhpArray::list([Value::Array(php_array!["priority" => -10])]),
        auto_lock.tag("ux_icons.registry")
    );
    // the raw on-demand registry drops out of the chain; the decorator takes its slot
    assert!(
        !container
            .get_definition(".ux_icons.iconify_on_demand_registry")
            .unwrap()
            .has_tag("ux_icons.registry")
    );
}

#[rstest]
fn testAutoLockRegistryIsRemovedWhenDisabled() {
    let container = build_container(php_array!["iconify" => php_array!["auto_lock" => false]]);

    assert!(!container.has_definition(".ux_icons.auto_lock_icon_registry"));
    assert!(
        container
            .get_definition(".ux_icons.iconify_on_demand_registry")
            .unwrap()
            .has_tag("ux_icons.registry")
    );
}

#[rstest]
fn testAutoLockRegistryIsRemovedWhenOnDemandDisabled() {
    let container = build_container(php_array!["iconify" => php_array!["on_demand" => false]]);

    assert!(!container.has_definition(".ux_icons.auto_lock_icon_registry"));
    assert!(!container.has_definition(".ux_icons.iconify_on_demand_registry"));
}

#[rstest]
fn testCustomIconFindersAreAutoconfigured() {
    let container = build_container(PhpArray::new());
    let autoconfigured = container.get_autoconfigured_instanceof();

    let definition = autoconfigured.get(ICON_FINDER_INTERFACE).unwrap();
    assert!(definition.tags().get(&"ux_icons.finder".into()).is_some());
}

#[rstest]
#[case::empty(PhpArray::new())]
#[case::attributes(php_array![
    "class" => "icon-large",
    "aria-hidden" => "true",
    "data-test" => 123,
])]
fn testValidIconAttributeConfiguration(#[case] value: PhpArray) {
    let processed_config = process(php_array!["default_icon_attributes" => value.clone()]).unwrap();

    assert_eq!(
        Some(&Value::Array(value)),
        processed_config.get(&"default_icon_attributes".into())
    );
}
