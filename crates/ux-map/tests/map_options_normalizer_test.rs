//! Port of `Symfony\UX\Map\Tests\MapOptionsNormalizerTest`.
//!
//! Upstream: symfony/ux-map tests/MapOptionsNormalizerTest.php

use php_value::{Value, php_array};
use symfony_ux_map::error::UNABLE_TO_DENORMALIZE_OPTIONS_EXCEPTION;
use symfony_ux_map::map_options_interface::equals;
use symfony_ux_map::map_options_normalizer;

use crate::dummy_options::{self, CLASS};
use crate::support::{assert_equals, expect_error, providers_lock};

#[test]
fn testDenormalizingWhenProviderKeyIsMissing() {
    let _lock = providers_lock();
    expect_error(
        map_options_normalizer::denormalize(&php_array![]),
        UNABLE_TO_DENORMALIZE_OPTIONS_EXCEPTION,
        Some(" the provider key \"@provider\" is missing in the normalized options."),
    );
}

#[test]
fn testDenormalizingWhenProviderIsNotSupported() {
    let _lock = providers_lock();
    expect_error(
        map_options_normalizer::denormalize(&php_array!["@provider" => "foo"]),
        UNABLE_TO_DENORMALIZE_OPTIONS_EXCEPTION,
        Some(
            " the provider \"foo\" is not supported. Supported providers are \"google\", \"leaflet\".",
        ),
    );
}

#[test]
fn testDenormalizingAndNormalizing() {
    let _registered = dummy_options::register_to_normalizer();

    let options = map_options_normalizer::denormalize(&php_array![
        "@provider" => "dummy",
        "mapId" => "abcdef",
        "mapType" => "satellite",
    ])
    .unwrap();

    assert_eq!(CLASS, options.class());
    assert_equals(
        &Value::Array(php_array!["mapId" => "abcdef", "mapType" => "satellite"]),
        &Value::Array(options.to_array()),
    );

    assert_equals(
        &Value::Array(php_array![
            "@provider" => "dummy",
            "mapId" => "abcdef",
            "mapType" => "satellite",
        ]),
        &Value::Array(map_options_normalizer::normalize(options.as_ref()).unwrap()),
    );

    let again = map_options_normalizer::denormalize(
        &map_options_normalizer::normalize(options.as_ref()).unwrap(),
    )
    .unwrap();
    assert!(equals(options.as_ref(), again.as_ref()));
}
