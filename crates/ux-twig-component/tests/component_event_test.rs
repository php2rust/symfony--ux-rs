//! tests/Integration/ComponentEventTest.php: names, data provider and
//! assertions are PHPUnit's, on the test kernel. The `ArrayLoader` the
//! first test sets is compiled by `build.rs` (`component_event.json`).
//!
//! Upstream: symfony/ux-twig-component tests/Integration/ComponentEventTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the listener and the test share the list of dispatched events"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php_value::PhpArray;
use rstest::rstest;
use symfony_event_dispatcher::{Closure, EventDispatcherInterface, Listener};
use symfony_ux_twig_component::event::post_mount_event::PostMountEvent;
use symfony_ux_twig_component::event::post_render_event::PostRenderEvent;
use symfony_ux_twig_component::event::pre_create_for_render_event::PreCreateForRenderEvent;
use symfony_ux_twig_component::event::pre_mount_event::PreMountEvent;
use symfony_ux_twig_component::event::pre_render_event::PreRenderEvent;
use symfony_ux_twig_component::test::interacts_with_twig_components::InteractsWithTwigComponents;
use twig::loader::CompiledArrayLoader;

use crate::kernel::{Kernel, generated, twig};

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
