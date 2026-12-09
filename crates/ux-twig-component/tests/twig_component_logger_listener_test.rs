//! tests/Unit/EventListener/TwigComponentLoggerListenerTest.php: names
//! and assertions are PHPUnit's. The listener keeps copies of the
//! events, so `assertSame()` on an event compares its class and its
//! mounted component (`MountedComponentHandle::ptr_eq`).
//!
//! Upstream: symfony/ux-twig-component tests/Unit/EventListener/TwigComponentLoggerListenerTest.php

use php_value::object::StdClass;
use php_value::value::new_object;
use php_value::{PhpArray, Value};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::event::post_render_event::PostRenderEvent;
use symfony_ux_twig_component::event::pre_render_event::PreRenderEvent;
use symfony_ux_twig_component::event_listener::twig_component_logger_listener::{
    LoggedEvent, TwigComponentLoggerListener,
};
use symfony_ux_twig_component::mounted_component::{
    ComponentAttributesHandle, MountedComponent, MountedComponentHandle,
};
use twig::runtime::escaper::EscaperRuntime;

/// `new MountedComponent('foo', new \stdClass(), new ComponentAttributes([], new EscaperRuntime()))`.
fn mounted() -> MountedComponentHandle {
    MountedComponentHandle::new(MountedComponent::new(
        "foo",
        new_object(StdClass::default()),
        ComponentAttributesHandle::new(ComponentAttributes::new(
            PhpArray::new(),
            EscaperRuntime::new(b"UTF-8"),
        )),
        Some(PhpArray::new()),
        PhpArray::new(),
    ))
}

/// `new PreRenderEvent($mounted, new ComponentMetadata(['template' => 'bar']), [])`.
fn pre_render_event(mounted: &MountedComponentHandle) -> PreRenderEvent {
    let mut config = PhpArray::new();
    config.insert("template", Value::from("bar"));
    PreRenderEvent::new(
        mounted.clone(),
        ComponentMetadata::new(config),
        PhpArray::new(),
    )
    .unwrap()
}

/// `assertSame($event, $logged)` for a pre-render event.
fn same_pre_render(expected: &PreRenderEvent, logged: &LoggedEvent) -> bool {
    matches!(logged, LoggedEvent::PreRender(event) if MountedComponentHandle::ptr_eq(event.mounted_component(), expected.mounted_component()))
}

/// `assertSame($event, $logged)` for a post-render event.
fn same_post_render(expected: &PostRenderEvent, logged: &LoggedEvent) -> bool {
    matches!(logged, LoggedEvent::PostRender(event) if MountedComponentHandle::ptr_eq(event.mounted_component(), expected.mounted_component()))
}

#[test]
fn testLoggerStoreEvents() {
    let logger = TwigComponentLoggerListener::new();
    assert!(logger.events().is_empty());

    let mounted = mounted();
    let event_a = pre_render_event(&mounted);
    logger.on_pre_render(&event_a);
    let event_b = PostRenderEvent::new(mounted);
    logger.on_post_render(&event_b);

    let events = logger.events();
    assert_eq!(2, events.len());
    assert!(same_pre_render(&event_a, &events[0].0));
    assert!(same_post_render(&event_b, &events[1].0));
}

#[test]
fn testLoggerReset() {
    let logger = TwigComponentLoggerListener::new();

    logger.on_pre_render(&pre_render_event(&mounted()));
    assert!(!logger.events().is_empty());

    logger.reset();
    assert!(logger.events().is_empty());
}
