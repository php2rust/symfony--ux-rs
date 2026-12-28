//! tests/Integration/ComponentEventTest.php: names, data provider and
//! assertions are PHPUnit's, on the test kernel. The `ArrayLoader` the
//! first test sets is compiled by `build.rs` (`component_event.json`).
//!
//! Upstream: symfony/ux-twig-component tests/Integration/ComponentEventTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the listener and the test share the list of dispatched events"
)]

use std::any::Any;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php_value::PhpArray;
use rstest::rstest;
use symfony_event_dispatcher::{Closure, EventDispatcherInterface, EventObject, Listener};
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::event::post_mount_event::PostMountEvent;
use symfony_ux_twig_component::event::post_render_event::PostRenderEvent;
use symfony_ux_twig_component::event::pre_create_for_render_event::PreCreateForRenderEvent;
use symfony_ux_twig_component::event::pre_mount_event::PreMountEvent;
use symfony_ux_twig_component::event::pre_render_event::PreRenderEvent;
use symfony_ux_twig_component::test::interacts_with_twig_components::InteractsWithTwigComponents;
use twig::loader::CompiledArrayLoader;

use crate::kernel::{EVENTS, Kernel, generated, twig};

#[rstest]
#[case::twig_component_tag("{% component \"FooBar:Baz\" %}{% endcomponent %}")]
#[case::twig_component_function("{{ component(\"FooBar:Baz\") }}")]
#[case::html_self_closing_tag("<twig:FooBar:Baz />")]
#[case::html_open_close_tag("<twig:FooBar:Baz></twig:FooBar:Baz>")]
fn testTemplateIsUpdatedByEventListener(#[case] syntax: &str) {
    let environment = twig();
    environment.set_loader(Rc::new(CompiledArrayLoader {
        templates: generated::component_event::TEMPLATES,
    }));

    let component = environment
        .create_template(syntax.as_bytes(), None)
        .unwrap();
    let result = component.render(&environment, PhpArray::new()).unwrap();

    assert_eq!(b"updated".as_slice(), result.as_slice());
}

#[test]
fn testEventsAreDispatchedForAnonymousComponentsWhenListenersExist() {
    let dispatched: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let kernel = Kernel::boot();
    let event_dispatcher = kernel.event_dispatcher();
    for event_class in [
        PreCreateForRenderEvent::CLASS,
        PreMountEvent::CLASS,
        PostMountEvent::CLASS,
        PreRenderEvent::CLASS,
        PostRenderEvent::CLASS,
    ] {
        let dispatched = Arc::clone(&dispatched);
        event_dispatcher
            .add_listener(
                event_class,
                Listener::Closure(Closure::new(move |event, _, _| {
                    dispatched.lock().unwrap().push(event.class());
                    Ok(())
                })),
                0,
            )
            .unwrap();
    }

    let twig = kernel.twig();
    twig.create_template(b"{{ component(\"BasicComponent\") }}", None)
        .unwrap()
        .render(twig, PhpArray::new())
        .unwrap();

    assert_eq!(
        vec![
            PreCreateForRenderEvent::CLASS,
            PreMountEvent::CLASS,
            PostMountEvent::CLASS,
            PreRenderEvent::CLASS,
            PostRenderEvent::CLASS,
        ],
        *dispatched.lock().unwrap()
    );
}

/// `ComponentEventRecorder`: `[$event::class, $componentName]` of each
/// event it receives.
type Recorder = Arc<Mutex<Vec<(&'static str, String)>>>;

/// `ComponentEventRecorder::__invoke($event)`.
#[expect(
    clippy::option_if_let_else,
    reason = "one branch for each event class, like upstream's match"
)]
fn record(recorder: &Recorder, event: &dyn EventObject) {
    let metadata_name = |metadata: &ComponentMetadata| metadata.name().unwrap().as_bytes().to_vec();
    let any: &dyn Any = event;
    let (class, name) = if let Some(event) = any.downcast_ref::<PreCreateForRenderEvent>() {
        (PreCreateForRenderEvent::CLASS, event.name().to_vec())
    } else if let Some(event) = any.downcast_ref::<PreMountEvent>() {
        (PreMountEvent::CLASS, metadata_name(event.metadata()))
    } else if let Some(event) = any.downcast_ref::<PostMountEvent>() {
        (
            PostMountEvent::CLASS,
            metadata_name(event.metadata().unwrap()),
        )
    } else if let Some(event) = any.downcast_ref::<PreRenderEvent>() {
        (PreRenderEvent::CLASS, metadata_name(event.metadata()))
    } else if let Some(event) = any.downcast_ref::<PostRenderEvent>() {
        (
            PostRenderEvent::CLASS,
            event.mounted_component().name().to_vec(),
        )
    } else {
        panic!("{}", event.class());
    };
    recorder
        .lock()
        .unwrap()
        .push((class, String::from_utf8(name).unwrap()));
}

/// Renders the template in the `scoped_listener` environment, and gives
/// the events that one of its two recorders got (both get the same ones).
fn scoped_listener_events(template: &str) -> Vec<(&'static str, String)> {
    let kernel = Kernel::try_boot("scoped_listener").unwrap();
    let recorders: [Recorder; 2] = Default::default();
    for recorder in &recorders {
        for event_class in EVENTS {
            let recorder = Arc::clone(recorder);
            kernel
                .event_dispatcher()
                .add_listener(
                    event_class,
                    Listener::Closure(Closure::new(move |event, _, _| {
                        record(&recorder, event);
                        Ok(())
                    })),
                    0,
                )
                .unwrap();
        }
    }

    let twig = kernel.twig();
    twig.create_template(template.as_bytes(), None)
        .unwrap()
        .render(twig, PhpArray::new())
        .unwrap();

    let [scoped, props_scoped] = recorders.map(|recorder| recorder.lock().unwrap().clone());
    assert_eq!(scoped, props_scoped);
    scoped
}

fn events(expected: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    expected
        .iter()
        .map(|(class, name)| (*class, (*name).to_owned()))
        .collect()
}

#[test]
fn testScopedListenersOnlyReceiveTheEventsOfTheComponentsInTheirScope() {
    // PreRender and PostRender have listeners outside the scope in this kernel, so every component still gets them
    assert_eq!(
        events(&[
            (PreCreateForRenderEvent::CLASS, "scoped_component"),
            (PreMountEvent::CLASS, "scoped_component"),
            (PostMountEvent::CLASS, "scoped_component"),
            (PreRenderEvent::CLASS, "scoped_component"),
            (PostRenderEvent::CLASS, "scoped_component"),
            (PreRenderEvent::CLASS, "BasicComponent"),
            (PostRenderEvent::CLASS, "BasicComponent"),
        ]),
        scoped_listener_events(
            "{{ component(\"scoped_component\") }}{{ component(\"BasicComponent\") }}"
        )
    );
}

#[test]
fn testPropsScopedListenersOnlyReceiveTheEventsOfTheComponentsRenderedWithOneOfTheirProps() {
    assert_eq!(
        events(&[
            (PreRenderEvent::CLASS, "BasicComponent"),
            (PostRenderEvent::CLASS, "BasicComponent"),
            (PreCreateForRenderEvent::CLASS, "BasicComponent"),
            (PreMountEvent::CLASS, "BasicComponent"),
            (PostMountEvent::CLASS, "BasicComponent"),
            (PreRenderEvent::CLASS, "BasicComponent"),
            (PostRenderEvent::CLASS, "BasicComponent"),
        ]),
        scoped_listener_events(
            "{{ component(\"BasicComponent\") }}{{ component(\"BasicComponent\", {dataScoped: true}) }}"
        )
    );
}
