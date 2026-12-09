//! Port of tests/Unit/DependencyInjection/LiveComponentConfigurationTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/DependencyInjection/LiveComponentConfigurationTest.php

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::Processor;
use symfony_ux_live_component::dependency_injection::live_component_extension::LiveComponentExtension;

/// `$processor->processConfiguration(new LiveComponentExtension(), $configs)`.
fn process(configs: &PhpArray) -> Result<PhpArray, symfony_config::Error> {
    Processor::new().process_configuration(&LiveComponentExtension::new(), configs)
}

fn secret(config: &PhpArray) -> Option<&Value> {
    config.get(&Key::from("secret"))
}

#[rstest]
fn testDefaultSecret() {
    let config = process(&PhpArray::new()).unwrap();

    assert_eq!(Some(&Value::from("%kernel.secret%")), secret(&config));
}

#[rstest]
fn testEmptySecretThrows() {
    let error = process(&php_array![
        "live_component" => php_array!["secret" => Value::Null],
    ])
    .unwrap_err();

    assert!(error.class().is_invalid_configuration());
    // expectExceptionMessage() checks that the message contains the text.
    let message = String::from_utf8_lossy(error.get_message()).into_owned();
    assert!(
        message.contains(
            "The path \"live_component.secret\" cannot contain an empty value, but got null."
        ),
        "{message}"
    );
}

#[rstest]
fn testCustomSecret() {
    let config = process(&php_array![
        "live_component" => php_array!["secret" => "my_secret"],
    ])
    .unwrap();

    assert_eq!(Some(&Value::from("my_secret")), secret(&config));
}
