//! Port of tests/Unit/DependencyInjection/Compiler/LiveComponentPassTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/DependencyInjection/Compiler/LiveComponentPassTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares its class registry (Arc)"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_ux_live_component::command::live_component_debug_command;
use symfony_ux_live_component::dependency_injection::compiler::live_component_pass::LiveComponentPass;
use symfony_ux_live_component::dependency_injection::service_objects::METADATA_FACTORY;
use symfony_ux_live_component::metadata::live_component_metadata_cache_warmer::LiveComponentMetadataCacheWarmer;

use crate::kernel_components;

const COMPONENT2: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\Component2";
const COMPONENT3: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\Component3";

/// The container of both tests, after the pass.
#[fixture]
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let mut classes = (*container.class_registry()).clone();
    kernel_components::register(&mut classes);
    container.set_class_registry(Arc::new(classes));
    for (id, class) in [
        (
            "ux.live_component.command.debug",
            live_component_debug_command::CLASS,
        ),
        ("ux.live_component.metadata_factory", METADATA_FACTORY),
        (
            "ux.live_component.metadata_cache_warmer",
            LiveComponentMetadataCacheWarmer::CLASS,
        ),
    ] {
        container.register(id, Some(class)).unwrap();
    }
    container
        .register("live", Some(COMPONENT2))
        .unwrap()
        .add_tag(
            "twig.component",
            php_array!["key" => "live", "live" => true],
        );
    container
        .register("not_live", Some(COMPONENT3))
        .unwrap()
        .add_tag("twig.component", php_array!["key" => "not_live"]);

    LiveComponentPass::new().process(&mut container).unwrap();
    container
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
fn testGivesTheLiveComponentClassesToTheMetadataCacheWarmer(container: ContainerBuilder) {
    let classes = argument(&container, "ux.live_component.metadata_cache_warmer", 1);

    assert!(classes.identical(&Value::Array(PhpArray::list([Value::from(COMPONENT2)]))));
}

#[rstest]
fn testListsTheHookMethodsOfEachLiveComponentClass(container: ContainerBuilder) {
    let hook_methods = argument(&container, "ux.live_component.metadata_factory", 4);

    let listener = |action: &str| php_array!["action" => action, "event" => "triggerIncrease"];
    let expected = Value::Array(php_array![
        COMPONENT2 => php_array![
            "pre_dehydrate" => php_array!["preDehydrateMethod"],
            "post_hydrate" => php_array!["postHydrateMethod"],
            "pre_re_render" => php_array!["preReRenderMethod"],
            "actions" => php_array!["increase", "redirect", "increaseEvent1", "increaseEvent2"],
            "listeners" => php_array![listener("increaseEvent1"), listener("increaseEvent2")],
        ],
    ]);
    assert!(expected.identical(&hook_methods), "{hook_methods:?}");
}
