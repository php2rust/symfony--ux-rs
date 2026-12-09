//! Port of tests/Unit/LiveResponderTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/LiveResponderTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_live_component::live_responder::LiveResponder;

fn data() -> PhpArray {
    php_array!["data_key" => "data_value"]
}

fn event(name: &str, target: Value) -> PhpArray {
    php_array![
        "event" => name,
        "data" => data(),
        "target" => target,
        "componentName" => Value::Null,
    ]
}

#[rstest]
fn testEmit() {
    let mut responder = LiveResponder::new();
    responder.emit("event_name1", data(), None);
    responder.emit("event_name2", data(), None);

    assert_eq!(
        php_array![
            event("event_name1", Value::Null),
            event("event_name2", Value::Null),
        ],
        responder.get_events_to_emit()
    );
}

#[rstest]
fn testEmitUp() {
    let mut responder = LiveResponder::new();
    responder.emit_up("event_name1", data(), None);
    responder.emit_up("event_name2", data(), None);

    assert_eq!(
        php_array![
            event("event_name1", Value::from("up")),
            event("event_name2", Value::from("up")),
        ],
        responder.get_events_to_emit()
    );
}

#[rstest]
fn testEmitSelf() {
    let mut responder = LiveResponder::new();
    responder.emit_self("event_name1", data());
    responder.emit_self("event_name2", data());

    assert_eq!(
        php_array![
            event("event_name1", Value::from("self")),
            event("event_name2", Value::from("self")),
        ],
        responder.get_events_to_emit()
    );
}

#[rstest]
fn testDispatchBrowserEvent() {
    let mut responder = LiveResponder::new();
    responder.dispatch_browser_event("event_name1", data());
    responder.dispatch_browser_event("event_name2", data());
    assert_eq!(
        php_array![
            php_array!["event" => "event_name1", "payload" => data()],
            php_array!["event" => "event_name2", "payload" => data()],
        ],
        responder.get_browser_events_to_dispatch()
    );
    responder.reset();
    assert_eq!(PhpArray::new(), responder.get_browser_events_to_dispatch());
}
