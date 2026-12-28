//! tests/Unit/DependencyInjection/Compiler/ComponentListenerScopesPassTest.php:
//! names and assertions are PHPUnit's.
//!
//! Upstream: symfony/ux-twig-component tests/Unit/DependencyInjection/Compiler/ComponentListenerScopesPassTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::argument::AbstractArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_event_dispatcher::dependency_injection::RegisterListenersPass;
use symfony_ux_twig_component::dependency_injection::compiler::component_listener_scopes_pass::{
    ComponentListenerScopesPass, SCOPED_LISTENER_TAG,
};
use symfony_ux_twig_component::event::post_mount_event::PostMountEvent;
use symfony_ux_twig_component::event::pre_mount_event::PreMountEvent;

/// `createContainer($listeners)`, processed by the pass: the scopes the
/// factory gets.
fn scopes(listeners: &[(&str, &str, PhpArray)]) -> Value {
    let mut container = ContainerBuilder::new();
    container
        .register(
            "event_dispatcher",
            Some("Symfony\\Component\\EventDispatcher\\EventDispatcher"),
        )
        .unwrap();
    container
        .register(
            "ux.twig_component.component_factory",
            Some("Symfony\\UX\\TwigComponent\\ComponentFactory"),
        )
        .unwrap()
        .set_arguments(php_array![
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            PhpArray::new(),
            PhpArray::new(),
            Value::Null,
            AbstractArgument::new("")
        ]);

    for (id, event_class, scope) in listeners {
        container
            .register(id, Some("ComponentEventRecorder"))
            .unwrap()
            .add_tag("kernel.event_listener", php_array!["event" => *event_class])
            .add_tag(SCOPED_LISTENER_TAG, scope.clone());
    }

    RegisterListenersPass::new()
        .process(&mut container)
        .unwrap();
    ComponentListenerScopesPass::new()
        .process(&mut container)
        .unwrap();

    container
        .get_definition("ux.twig_component.component_factory")
        .unwrap()
        .argument(7)
        .unwrap()
}

#[test]
fn testTheScopesOfTheListenersOfAnEventAreMerged() {
    let scopes = scopes(&[
        (
            "live_listener",
            PostMountEvent::CLASS,
            php_array!["metadata" => "live"],
        ),
        (
            "data_model_listener",
            PostMountEvent::CLASS,
            php_array!["props" => php_array!["data-model", "dataModel"]],
        ),
    ]);

    assert_eq!(
        Value::Array(php_array![PostMountEvent::CLASS => php_array![
            "live",
            php_array!["data-model" => true, "dataModel" => true],
            2
        ]]),
        scopes
    );
}

#[test]
fn testAnEventWhoseListenersNameDifferentMetadataKeysIsNotScoped() {
    let scopes = scopes(&[
        (
            "live_listener",
            PreMountEvent::CLASS,
            php_array!["metadata" => "live"],
        ),
        (
            "other_listener",
            PreMountEvent::CLASS,
            php_array!["metadata" => "other"],
        ),
    ]);

    assert_eq!(Value::Array(PhpArray::new()), scopes);
}

#[test]
fn testTheFactoryGetsNoScopeWithoutAScopedListener() {
    assert_eq!(Value::Array(PhpArray::new()), scopes(&[]));
}
