//! Port of tests/DependencyInjection/ConfigurationTest.php.
//!
//! Upstream: symfony/ux-cropperjs tests/DependencyInjection/ConfigurationTest.php

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::Processor;
use symfony_ux_cropperjs::dependency_injection::configuration::Configuration;

/// `process($config)`.
fn process(config: PhpArray) -> Result<PhpArray, symfony_config::Error> {
    Processor::new().process_configuration(&Configuration, &PhpArray::list([Value::Array(config)]))
}

/// `$config[$key]`.
fn get(config: &PhpArray, key: &str) -> Value {
    config.get(&Key::from(key)).cloned().unwrap_or_default()
}

#[test]
fn testDefaultConfiguration() {
    let config = process(PhpArray::new()).unwrap();

    assert!(Value::from("gd").identical(&get(&config, "driver")));
    assert!(get(&config, "driver_service").is_null());
}

#[rstest]
#[case::gd("gd")]
#[case::imagick("imagick")]
#[case::vips("vips")]
fn testValidDriversAreAccepted(#[case] driver: &str) {
    let config = process(php_array!["driver" => driver]).unwrap();

    assert!(Value::from(driver).identical(&get(&config, "driver")));
}

#[test]
fn testInvalidDriverIsRejected() {
    let error = process(php_array!["driver" => "bogus"]).unwrap_err();

    assert!(error.class().is_invalid_configuration());
}
