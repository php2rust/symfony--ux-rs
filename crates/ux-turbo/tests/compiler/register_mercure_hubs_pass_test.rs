//! Upstream: symfony/ux-turbo tests/Compiler/RegisterMercureHubsPassTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the deprecation handler shares the collected messages"
)]

use std::cell::RefCell;
use std::rc::Rc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ClassRegistry, ContainerBuilder};
use symfony_deprecation_contracts::with_handler;
use symfony_ux_turbo::classes::TURBO_STREAM_LISTEN_RENDERER;
use symfony_ux_turbo::dependency_injection::compiler::register_mercure_hubs_pass::RegisterMercureHubsPass;
use symfony_ux_turbo::service_objects::register_classes;

/// A container with the `hub` service tagged `mercure.hub`, after the
/// pass.
fn processed() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .register("hub", None)
        .unwrap()
        .add_tag("mercure.hub", PhpArray::new());
    RegisterMercureHubsPass.process(&mut container).unwrap();
    container
}

/// `$definition->getTag($name)[1]`.
fn second_tag(container: &ContainerBuilder, id: &str, name: &str) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .tag(name)
        .get(&Key::Int(1))
        .cloned()
        .unwrap_or_default()
}

#[test]
fn testProcess() {
    let container = processed();

    assert_eq!(
        (true, true, true),
        (
            container.has("turbo.mercure.hub.renderer"),
            container.has("turbo.mercure.hub.stream_source_renderer"),
            container.has("turbo.mercure.hub.broadcaster"),
        )
    );
}

#[test]
fn testRendererServiceIsDeprecated() {
    let container = processed();
    let renderer = container
        .get_definition("turbo.mercure.hub.renderer")
        .unwrap();

    assert_eq!(
        (
            true,
            Some(
                "The \"turbo.mercure.hub.renderer\" service is deprecated since Symfony UX 3.1, use \"turbo.mercure.hub.stream_source_renderer\" with turbo_stream_from() or the <twig:Turbo:Stream:From> Twig component instead. It will be removed in 4.0.".to_owned()
            ),
            false,
        ),
        (
            renderer.is_deprecated(),
            renderer
                .deprecation("turbo.mercure.hub.renderer")
                .map(|deprecation| deprecation.message),
            container
                .get_definition("turbo.mercure.hub.stream_source_renderer")
                .unwrap()
                .is_deprecated(),
        )
    );
}

/// The renderer is registered for every hub, and the container
/// compilation loads its class (e.g. to read its attributes): loading it
/// must not trigger a deprecation, for applications not using
/// `turbo_stream_listen()`. PHP's `class_exists()` is the registration
/// of the class for the container.
#[test]
fn testLoadingRendererClassDoesNotTriggerDeprecation() {
    let deprecations = Rc::new(RefCell::new(Vec::new()));
    let collected = Rc::clone(&deprecations);
    let exists = with_handler(
        move |deprecation| collected.borrow_mut().push(deprecation.message.clone()),
        || {
            let mut registry = ClassRegistry::new();
            register_classes(&mut registry);
            registry.class(TURBO_STREAM_LISTEN_RENDERER).is_some()
        },
    );

    assert_eq!((true, Vec::<Vec<u8>>::new()), (exists, deprecations.take()));
}

#[test]
fn testProcessWithDefault() {
    let mut container = ContainerBuilder::new();
    container
        .register("hub1", None)
        .unwrap()
        .add_tag("mercure.hub", PhpArray::new());
    container
        .register("default_hub", None)
        .unwrap()
        .add_tag("mercure.hub", php_array!["default" => true]);
    RegisterMercureHubsPass.process(&mut container).unwrap();

    assert_eq!(
        (true, true),
        (
            Value::Array(php_array!["transport" => "default"]).identical(&second_tag(
                &container,
                "turbo.mercure.default_hub.renderer",
                "turbo.renderer.stream_listen",
            )),
            Value::Array(php_array!["transport" => "default"]).identical(&second_tag(
                &container,
                "turbo.mercure.default_hub.stream_source_renderer",
                "turbo.stream_source_renderer",
            )),
        )
    );
}

#[test]
fn testProcessPassesTheCookieDomainErrorsSettingToTheStreamSourceRenderer() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter(
            ".turbo.mercure.ignore_cookie_domain_errors",
            Value::Bool(true),
        )
        .unwrap();
    container
        .register("hub", None)
        .unwrap()
        .add_tag("mercure.hub", PhpArray::new());
    RegisterMercureHubsPass.process(&mut container).unwrap();

    let definition = container
        .get_definition("turbo.mercure.hub.stream_source_renderer")
        .unwrap();
    assert!(Value::Bool(true).identical(&definition.argument(4).unwrap()));
    assert_eq!(
        Some(&Reference::with_behavior("logger", InvalidBehavior::Null)),
        Reference::from_value(&definition.argument(5).unwrap())
    );
    assert!(
        Value::Array(php_array![php_array!["channel" => "turbo"]])
            .identical(&Value::Array(definition.tag("monolog.logger")))
    );
}

#[test]
fn testProcessDoesNotIgnoreCookieDomainErrorsByDefault() {
    let container = processed();

    assert!(
        Value::Bool(false).identical(
            &container
                .get_definition("turbo.mercure.hub.stream_source_renderer")
                .unwrap()
                .argument(4)
                .unwrap()
        )
    );
}
