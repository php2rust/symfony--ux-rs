//! tests/Integration/RenderVariablesTest.php: names and assertions are
//! PHPUnit's.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/RenderVariablesTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the listener and the test share the variables"
)]

use std::sync::{Arc, Mutex};

use php_value::{Key, PhpArray, Value, php_array};
use symfony_event_dispatcher::{Closure, EventDispatcherInterface, Listener};
use symfony_ux_twig_component::event::pre_render_event::{EMBEDDED, PreRenderEvent};
use symfony_ux_twig_component::test::interacts_with_twig_components::InteractsWithTwigComponents;

use crate::kernel::Kernel;

fn capture_render_variables(template: &str, context: PhpArray) -> PhpArray {
    let kernel = Kernel::boot();
    let variables: Arc<Mutex<Option<PhpArray>>> = Arc::default();
    let captured = Arc::clone(&variables);
    kernel
        .event_dispatcher()
        .add_listener(
            PreRenderEvent::CLASS,
            Listener::Closure(Closure::new(move |event, _, _| {
                let event = event.downcast_ref::<PreRenderEvent>().unwrap();
                captured
                    .lock()
                    .unwrap()
                    .get_or_insert_with(|| event.variables().clone());
                Ok(())
            })),
            0,
        )
        .unwrap();

    let twig = kernel.twig();
    twig.create_template(template.as_bytes(), None)
        .unwrap()
        .render(twig, context)
        .unwrap();

    variables
        .lock()
        .unwrap()
        .take()
        .expect("The PreRenderEvent was not dispatched.")
}

#[test]
fn testEmbeddedComponentVariablesKeepTheirOrderAndPrecedence() {
    let variables = capture_render_variables(
        "{% component \"component_a\" with { propA: \"fromProp\", propB: \"mounted\" } %}{% endcomponent %}",
        php_array!["propA" => "fromContext", "outer" => "fromContext"],
    );

    let expected_keys = ["propA", "outer", EMBEDDED, "propB", "attributes"].map(Key::from);
    let keys: Vec<Key> = variables
        .keys()
        .filter(|key| expected_keys.contains(key))
        .cloned()
        .collect();

    assert_eq!(expected_keys.as_slice(), keys);
    assert_eq!(
        Some(&Value::from("fromProp")),
        variables.get(&Key::from("propA"))
    );
    assert_eq!(
        Some(&Value::from("fromContext")),
        variables.get(&Key::from("outer"))
    );
    assert_eq!(
        Some(&Value::Bool(true)),
        variables.get(&Key::from(EMBEDDED))
    );
}

#[test]
fn testIntegerContextKeysAreRenumbered() {
    let variables = capture_render_variables(
        "{% component \"component_a\" with { propA: \"a\", propB: \"b\" } %}{% endcomponent %}",
        php_array![7 => "seven", 9 => "nine"],
    );

    assert_eq!(Some(&Value::from("seven")), variables.get(&Key::Int(0)));
    assert_eq!(Some(&Value::from("nine")), variables.get(&Key::Int(1)));
    assert!(!variables.contains_key(&Key::Int(7)));
    assert!(!variables.contains_key(&Key::Int(9)));
}

#[test]
fn testNonEmbeddedComponentVariablesKeepTheirOrder() {
    let variables = capture_render_variables(
        "{{ component(\"component_a\", { propA: \"a\", propB: \"b\" }) }}",
        PhpArray::new(),
    );

    let keys: Vec<Key> = variables.keys().cloned().collect();
    assert_eq!(
        ["propA", "propB", "attributes"].map(Key::from).as_slice(),
        keys
    );
}
