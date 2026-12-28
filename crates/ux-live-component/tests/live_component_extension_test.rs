//! Port of tests/Unit/DependencyInjection/LiveComponentExtensionTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/DependencyInjection/LiveComponentExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container takes its extensions and class registry as Arc"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ContainerBuilder, ParameterBag};
use symfony_ux_live_component::dependency_injection::live_component_extension::LiveComponentExtension;
use symfony_ux_live_component::register_classes;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// `createContainer()`.
#[fixture]
fn container() -> ContainerBuilder {
    let parameters = php_array![
        "kernel.cache_dir" => DIR,
        "kernel.project_dir" => DIR,
        "kernel.charset" => "UTF-8",
        "kernel.debug" => false,
        "kernel.bundles" => PhpArray::new(),
        "kernel.bundles_metadata" => PhpArray::new(),
    ];
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    // What PHP's autoloader knows of the package's classes.
    let mut classes = (*container.class_registry()).clone();
    register_classes(&mut classes);
    container.set_class_registry(Arc::new(classes));
    container
}

/// `compileContainer($container)`.
fn compile_container(container: &mut ContainerBuilder) {
    let config = container.get_compiler_pass_config();
    config.set_optimization_passes(Vec::new());
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());
    container.compile(false).unwrap();
}

/// `$container->getDefinition($id)->getArgument($index)`.
fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .argument(index)
        .unwrap()
}

#[rstest]
fn testKernelSecretIsUsedByDefault(mut container: ContainerBuilder) {
    container.register_extension(Arc::new(LiveComponentExtension::new()));
    container
        .load_from_extension("live_component", Some(PhpArray::new()))
        .unwrap();
    compile_container(&mut container);

    assert_eq!(
        Value::from("%kernel.secret%"),
        argument(&container, "ux.live_component.component_hydrator", 4)
    );
    assert_eq!(
        Value::from("%kernel.secret%"),
        argument(&container, "ux.live_component.fingerprint_calculator", 0)
    );
}

#[rstest]
fn testCustomSecretIsUsedInDefinition(mut container: ContainerBuilder) {
    container.register_extension(Arc::new(LiveComponentExtension::new()));
    container
        .load_from_extension(
            "live_component",
            Some(php_array!["secret" => "custom_secret"]),
        )
        .unwrap();
    compile_container(&mut container);

    assert_eq!(
        Value::from("custom_secret"),
        argument(&container, "ux.live_component.component_hydrator", 4)
    );
    assert_eq!(
        Value::from("custom_secret"),
        argument(&container, "ux.live_component.fingerprint_calculator", 0)
    );
}

#[rstest]
fn testMetadataFactoryReadsTheCacheWhenNotInDebugMode(mut container: ContainerBuilder) {
    container.register_extension(Arc::new(LiveComponentExtension::new()));
    container
        .load_from_extension("live_component", Some(PhpArray::new()))
        .unwrap();
    compile_container(&mut container);

    let cache = argument(&container, "ux.live_component.metadata_factory", 3);

    let reference = Reference::from_value(&cache).expect("a Reference");
    assert_eq!("cache.ux.live_component", reference.id());
}

#[rstest]
fn testMetadataFactoryHasNoCacheInDebugMode(mut container: ContainerBuilder) {
    container
        .set_parameter("kernel.debug", Value::Bool(true))
        .unwrap();
    container.register_extension(Arc::new(LiveComponentExtension::new()));
    container
        .load_from_extension("live_component", Some(PhpArray::new()))
        .unwrap();
    compile_container(&mut container);

    let cache = argument(&container, "ux.live_component.metadata_factory", 3);

    assert!(cache.is_null());
}
