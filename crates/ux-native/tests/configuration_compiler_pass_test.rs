//! Port of `ConfigurationCompilerPassTest`: the configuration services
//! and the configuration builder's `add()` calls.
//!
//! Upstream: symfony/ux-native tests/ConfigurationCompilerPassTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares its class registry (Arc)"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition};
use symfony_ux_native::configuration_builder::CLASS as CONFIGURATION_BUILDER;
use symfony_ux_native::configuration_compiler_pass::ConfigurationCompilerPass;

use crate::fixtures::{
    ANDROID_CONFIGURATION_FACTORY, INVALID_RETURN_TYPE_CONFIGURATION_PROVIDER,
    STATIC_METHOD_CONFIGURATION_PROVIDER, register_classes,
};

/// `new ContainerBuilder()`, its class registry knowing the fixtures.
#[fixture]
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let mut registry = (*container.class_registry()).clone();
    register_classes(&mut registry);
    container.set_class_registry(Arc::new(registry));
    container
}

/// `$container->setDefinition('.ux_native.configuration_builder', new
/// Definition(ConfigurationBuilder::class, ['/tmp']))`.
fn set_builder(container: &mut ContainerBuilder) {
    container
        .set_definition(
            ".ux_native.configuration_builder",
            Definition::new(Some(CONFIGURATION_BUILDER), php_array!["/tmp"]),
        )
        .expect("setDefinition");
}

/// `new Definition($class)` tagged `$tag` with `$attributes`.
fn tagged(class: &str, tag: &str, attributes: PhpArray) -> Definition {
    let definition = Definition::new(Some(class), PhpArray::new());
    definition.add_tag(tag, attributes);
    definition
}

/// `$pass->process($container)`, expecting `\InvalidArgumentException`
/// with `message`.
fn assert_invalid_argument(container: &mut ContainerBuilder, message: &str) {
    let error = ConfigurationCompilerPass
        .process(container)
        .expect_err("InvalidArgumentException");
    assert_eq!("InvalidArgumentException", error.class());
    assert!(error.message().contains(message), "{}", error.message());
}

/// Element `index` of a method call or tag list.
fn at(array: &PhpArray, index: i64) -> Value {
    array.get(&Key::Int(index)).cloned().unwrap_or(Value::Null)
}

#[rstest]
fn testEarlyReturnWhenNoConfigurationBuilder(mut container: ContainerBuilder) {
    // Should not throw any exception
    ConfigurationCompilerPass
        .process(&mut container)
        .expect("process");

    assert!(!container.has_definition(".ux_native.configuration_builder"));
}

#[rstest]
fn testThrowsExceptionWhenPathIsMissing(mut container: ContainerBuilder) {
    set_builder(&mut container);
    container
        .set_definition(
            "test.config_without_path",
            tagged("stdClass", "ux_native.configuration", PhpArray::new()),
        )
        .expect("setDefinition");

    assert_invalid_argument(
        &mut container,
        "The path is missing for \"test.config_without_path\"",
    );
}

#[rstest]
fn testThrowsExceptionForStaticMethod(mut container: ContainerBuilder) {
    set_builder(&mut container);
    container
        .set_definition(
            "test.static_provider",
            tagged(
                STATIC_METHOD_CONFIGURATION_PROVIDER,
                "ux_native.configuration_provider",
                PhpArray::new(),
            ),
        )
        .expect("setDefinition");

    assert_invalid_argument(
        &mut container,
        "The method \"Symfony\\UX\\Native\\Tests\\Fixtures\\StaticMethodConfigurationProvider::v1()\" annotated with #[AsNativeConfiguration] must not be static.",
    );
}

#[rstest]
fn testThrowsExceptionForWrongReturnType(mut container: ContainerBuilder) {
    set_builder(&mut container);
    container
        .set_definition(
            "test.invalid_return_type_provider",
            tagged(
                INVALID_RETURN_TYPE_CONFIGURATION_PROVIDER,
                "ux_native.configuration_provider",
                PhpArray::new(),
            ),
        )
        .expect("setDefinition");

    assert_invalid_argument(
        &mut container,
        "The method \"Symfony\\UX\\Native\\Tests\\Fixtures\\InvalidReturnTypeConfigurationProvider::v1()\" annotated with #[AsNativeConfiguration] must have a return type of \"Symfony\\UX\\Native\\Configuration\\Configuration\".",
    );
}

#[rstest]
fn testRegistersAttributeConfigurations(mut container: ContainerBuilder) {
    set_builder(&mut container);
    container
        .set_definition(
            "test.android_provider",
            tagged(
                ANDROID_CONFIGURATION_FACTORY,
                "ux_native.configuration_provider",
                PhpArray::new(),
            ),
        )
        .expect("setDefinition");

    ConfigurationCompilerPass
        .process(&mut container)
        .expect("process");

    // The child definition should be registered
    let child_id = ".ux_native.configuration.AndroidConfigurationFactory.v1";
    assert!(container.has_definition(child_id));
    let child_definition = container.get_definition(child_id).expect("definition");
    assert!(child_definition.has_tag("ux_native.configuration"));
    let tags = child_definition.tag("ux_native.configuration");
    let path = at(&tags, 0)
        .as_array()
        .and_then(|tag| tag.get(&Key::from("path")).cloned());
    assert_eq!(Some(Value::from("/config/android_v1.json")), path);

    // The builder should have a method call registered for the tag
    let builder_definition = container
        .get_definition(".ux_native.configuration_builder")
        .expect("definition");
    let method_calls = builder_definition.method_calls();
    assert!(!method_calls.is_empty());
    let first = at(&method_calls, 0);
    assert_eq!(
        Value::from("add"),
        at(first.as_array().expect("method call"), 0)
    );
}

#[rstest]
fn testRegistersManualTaggedConfigurations(mut container: ContainerBuilder) {
    set_builder(&mut container);
    container
        .set_definition(
            "test.ios_config",
            tagged(
                "stdClass",
                "ux_native.configuration",
                php_array!["path" => "/config/ios_v1.json"],
            ),
        )
        .expect("setDefinition");

    ConfigurationCompilerPass
        .process(&mut container)
        .expect("process");

    let builder_definition = container
        .get_definition(".ux_native.configuration_builder")
        .expect("definition");
    let method_calls = builder_definition.method_calls();
    assert_eq!(1, method_calls.len());
    let call = at(&method_calls, 0);
    let call = call.as_array().expect("method call");
    assert_eq!(Value::from("add"), at(call, 0));
    assert_eq!(
        Value::from("/config/ios_v1.json"),
        at(at(call, 1).as_array().expect("arguments"), 0)
    );
}
