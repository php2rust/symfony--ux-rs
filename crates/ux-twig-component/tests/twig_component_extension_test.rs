//! Port of tests/Unit/DependencyInjection/TwigComponentExtensionTest.php.
//!
//! `testFallbackToEnvironmentConfiguratorWithoutSafeClassPass` is not
//! ported: upstream skips it when `SafeClassPass` exists, and symfony-rs's
//! twig-bundle has it.
//!
//! Upstream: symfony/ux-twig-component tests/Unit/DependencyInjection/TwigComponentExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container takes its extensions and class registry as Arc"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::{ContainerBuilder, ParameterBag, Reference};
use symfony_ux_twig_component::dependency_injection::twig_component_extension::TwigComponentExtension;
use symfony_ux_twig_component::{component_attributes, register_classes};

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

/// `createContainer()`. The anonymous `new class {}` of `TwigBundle`
/// is a non-null value; the extension only checks `isset()`.
#[fixture]
fn container() -> ContainerBuilder {
    let parameters = php_array![
        "kernel.cache_dir" => DIR,
        "kernel.build_dir" => DIR,
        "kernel.charset" => "UTF-8",
        "kernel.debug" => true,
        "kernel.project_dir" => DIR,
        "kernel.bundles" => php_array![
            "TwigBundle" => "class@anonymous",
            "TwigComponentBundle" => "Symfony\\UX\\TwigComponent\\TwigComponentBundle",
        ],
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

/// Registers the extension and loads `$config` into it.
fn load(container: &mut ContainerBuilder, config: PhpArray) {
    container.register_extension(Arc::new(TwigComponentExtension::new()));
    container
        .load_from_extension("twig_component", Some(config))
        .unwrap();
}

/// The data collector's third argument, `collect_components`.
fn collect_components(container: &ContainerBuilder) -> Value {
    container
        .get_definition("ux.twig_component.data_collector")
        .unwrap()
        .argument(2)
        .unwrap()
}

#[rstest]
fn testDataCollectorWithDebugMode(mut container: ContainerBuilder) {
    container.set_parameter("kernel.debug", true).unwrap();
    load(
        &mut container,
        php_array!["defaults" => PhpArray::new(), "anonymous_template_directory" => "components/"],
    );
    compile_container(&mut container);

    assert!(container.has_definition("ux.twig_component.data_collector"));
    assert_eq!(Value::Bool(true), collect_components(&container));
}

#[rstest]
fn testDataCollectorWithCollectComponentsDisabled(mut container: ContainerBuilder) {
    container.set_parameter("kernel.debug", true).unwrap();
    load(
        &mut container,
        php_array![
            "defaults" => PhpArray::new(),
            "anonymous_template_directory" => "components/",
            "profiler" => php_array!["collect_components" => false],
        ],
    );
    compile_container(&mut container);

    assert!(container.has_definition("ux.twig_component.data_collector"));
    assert_eq!(Value::Bool(false), collect_components(&container));
}

#[rstest]
fn testDataCollectorNotLoadedInProductionByDefault(mut container: ContainerBuilder) {
    container.set_parameter("kernel.debug", false).unwrap();
    load(
        &mut container,
        php_array!["defaults" => PhpArray::new(), "anonymous_template_directory" => "components/"],
    );
    compile_container(&mut container);

    assert!(!container.has_definition("ux.twig_component.data_collector"));
}

#[rstest]
fn testDataCollectorWithDebugModeCanBeDisabled(mut container: ContainerBuilder) {
    container.set_parameter("kernel.debug", true).unwrap();
    load(
        &mut container,
        php_array![
            "defaults" => PhpArray::new(),
            "anonymous_template_directory" => "components/",
            "profiler" => false,
        ],
    );
    compile_container(&mut container);

    assert!(!container.has_definition("ux.twig_component.data_collector"));
}

#[rstest]
fn testSafeClassPassIntegration(mut container: ContainerBuilder) {
    load(
        &mut container,
        php_array!["defaults" => PhpArray::new(), "anonymous_template_directory" => "components/"],
    );
    compile_container(&mut container);

    assert!(!container.has_definition("ux.twig_component.twig.environment_configurator"));
    assert!(container.has_definition(component_attributes::CLASS));
    let def = container
        .get_definition(component_attributes::CLASS)
        .unwrap();
    assert!(def.has_tag("twig.safe_class"));
    assert_eq!(
        php_array![php_array!["strategy" => "html"]],
        def.tag("twig.safe_class")
    );
}

/// The cache of the component properties, their third argument.
fn component_properties_cache(container: &ContainerBuilder) -> Value {
    container
        .get_definition("ux.twig_component.component_properties")
        .unwrap()
        .argument(2)
        .unwrap()
}

#[rstest]
fn testComponentPropertiesAreNotCachedInDebugMode(mut container: ContainerBuilder) {
    container.set_parameter("kernel.debug", true).unwrap();
    load(
        &mut container,
        php_array!["defaults" => PhpArray::new(), "anonymous_template_directory" => "components/"],
    );
    compile_container(&mut container);

    assert_eq!(Value::Null, component_properties_cache(&container));
}

#[rstest]
fn testComponentPropertiesAreCachedInProduction(mut container: ContainerBuilder) {
    container.set_parameter("kernel.debug", false).unwrap();
    load(
        &mut container,
        php_array!["defaults" => PhpArray::new(), "anonymous_template_directory" => "components/"],
    );
    compile_container(&mut container);

    let cache = component_properties_cache(&container);

    assert_eq!(
        Some("cache.ux.twig_component"),
        Reference::from_value(&cache).map(Reference::id)
    );
}

/// `new ServiceLocatorArgument(new TaggedIteratorArgument(...,
/// indexAttribute: 'key', needsIndexes: true))`: the other arguments have
/// the default values of PHP, so `$excludeSelf` is true. Not upstream's.
#[rstest]
fn the_locator_of_the_renderers_excludes_its_own_service(mut container: ContainerBuilder) {
    load(
        &mut container,
        php_array!["defaults" => PhpArray::new(), "anonymous_template_directory" => "components/"],
    );
    compile_container(&mut container);

    let locator = container
        .get_definition("ux.twig_component.twig.component_runtime")
        .unwrap()
        .argument(1)
        .unwrap();
    let renderers = ServiceLocatorArgument::from_value(&locator)
        .and_then(|locator| locator.tagged_iterator_argument())
        .unwrap();

    assert!(renderers.exclude_self());
}
