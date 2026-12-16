//! The fixture classes of upstream's tests, declared to a class registry
//! as PHP's reflection would see them (methods, attributes, return
//! types), with the Rust code of the methods the container calls.
//!
//! Upstream: symfony/ux-native tests/Fixtures/InvalidReturnTypeConfigurationProvider.php tests/Fixtures/StaticMethodConfigurationProvider.php tests/AndroidConfigurationFactory.php tests/IosConfigurationFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "configurations are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Thrown, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_ux_native::attribute::as_native_configuration::AsNativeConfiguration;
use symfony_ux_native::attribute::as_native_configuration_provider::AsNativeConfigurationProvider;
use symfony_ux_native::configuration::CONFIGURATION_CLASS;
use symfony_ux_native::service_objects::ConfigurationObject;
use symfony_ux_native::{Configuration, Rule};

/// `InvalidReturnTypeConfigurationProvider::class`.
pub const INVALID_RETURN_TYPE_CONFIGURATION_PROVIDER: &str =
    "Symfony\\UX\\Native\\Tests\\Fixtures\\InvalidReturnTypeConfigurationProvider";
/// `StaticMethodConfigurationProvider::class`.
pub const STATIC_METHOD_CONFIGURATION_PROVIDER: &str =
    "Symfony\\UX\\Native\\Tests\\Fixtures\\StaticMethodConfigurationProvider";
/// `AndroidConfigurationFactory::class`.
pub const ANDROID_CONFIGURATION_FACTORY: &str =
    "Symfony\\UX\\Native\\Tests\\AndroidConfigurationFactory";
/// `IosConfigurationFactory::class`.
pub const IOS_CONFIGURATION_FACTORY: &str = "Symfony\\UX\\Native\\Tests\\IosConfigurationFactory";

/// A provider class: `#[AsNativeConfigurationProvider]`, final, with the
/// method `v1`.
fn provider(class: &str, v1: MethodMetadata) -> ClassMetadata {
    let mut metadata = ClassMetadata::class(class).with_method(v1);
    metadata.is_final = true;
    metadata
        .attributes
        .push(AsNativeConfigurationProvider::metadata());
    metadata
}

/// `public function v1()` with `#[AsNativeConfiguration($path)]`.
fn v1(path: &str, return_type: &str) -> MethodMetadata {
    let mut method = MethodMetadata::public("v1").with_return_type(return_type);
    method
        .attributes
        .push(AsNativeConfiguration::metadata(path));
    method
}

/// `AndroidConfigurationFactory::v1()`.
fn android_v1() -> Configuration {
    Configuration::new(
        Some(php_array!["use_local_db" => false]),
        Some(vec![Rule::new(
            Some(php_array!["/articles/.*"]),
            Some(php_array!["context" => "default", "pull_to_refresh_enabled" => false]),
        )]),
    )
}

/// `IosConfigurationFactory::v1()`.
fn ios_v1() -> Configuration {
    Configuration::new(
        Some(php_array![
            "use_local_db" => true,
            "cable" => php_array![
                "script_url" => "https://hotwire-native-demo.dev/configurations/action_cable.js",
            ],
        ]),
        Some(vec![Rule::new(
            Some(php_array![".*"]),
            Some(php_array!["context" => "default", "pull_to_refresh_enabled" => true]),
        )]),
    )
}

/// An `AndroidConfigurationFactory` object.
#[derive(Debug)]
pub struct AndroidConfigurationFactoryObject;

impl PhpObject for AndroidConfigurationFactoryObject {
    fn class(&self) -> &str {
        ANDROID_CONFIGURATION_FACTORY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["v1".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("v1")
            .then(|| Ok(ConfigurationObject::value(Arc::new(android_v1()))))
    }
}

/// Declares the fixture classes to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_class(provider(
        INVALID_RETURN_TYPE_CONFIGURATION_PROVIDER,
        v1("/config/invalid.json", "array"),
    ));
    registry.add_class(provider(
        STATIC_METHOD_CONFIGURATION_PROVIDER,
        v1("/config/static.json", CONFIGURATION_CLASS)
            .with_static(true)
            .with_implementation(|_| {
                Ok(ConfigurationObject::value(Arc::new(Configuration::new(
                    Some(php_array!["static" => true]),
                    None,
                ))))
            }),
    ));
    registry.add_class(
        provider(
            ANDROID_CONFIGURATION_FACTORY,
            v1("/config/android_v1.json", CONFIGURATION_CLASS),
        )
        .with_constructor(|_| Ok(Value::new_object(AndroidConfigurationFactoryObject))),
    );
    let mut ios = ClassMetadata::class(IOS_CONFIGURATION_FACTORY).with_method(
        MethodMetadata::public("v1")
            .with_static(true)
            .with_return_type(CONFIGURATION_CLASS)
            .with_implementation(|_| Ok(ConfigurationObject::value(Arc::new(ios_v1())))),
    );
    ios.is_final = true;
    registry.add_class(ios);
}
