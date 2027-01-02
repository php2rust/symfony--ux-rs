//! Port of tests/Unit/LiveResponderTest.php. The calls by name of a
//! component that is a PHP object are checked against
//! `tests/data/live_responder.json` (recorded with `scripts/record.sh
//! live-responder`).
//!
//! Upstream: symfony/ux-live-component tests/Unit/LiveResponderTest.php

use php_value::json::decode_assoc;
use php_value::{Handle, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_live_component::dependency_injection::live_responder_object::live_responder_value;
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

/// `$responder->$method(...$arguments)`, and what the responder holds
/// after it, as the recorder writes them.
fn call_by_name(case: &PhpArray) -> PhpArray {
    let member = |name: &str| case.get(&name.into()).cloned().unwrap_or_default();
    let responder = live_responder_value(Handle::new(LiveResponder::new()));
    let call = |method: &str, arguments: &[Value]| {
        responder
            .as_object()
            .and_then(|object| object.call_method(method, arguments))
            .unwrap()
    };
    let arguments: Vec<Value> = member("arguments")
        .as_array()
        .unwrap()
        .values()
        .cloned()
        .collect();
    let method = member("method")
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut result = php_array!["method" => member("method"), "arguments" => member("arguments")];
    match call(&method, &arguments) {
        Ok(returned) => {
            result.insert("returned", returned);
            result.insert("events", call("getEventsToEmit", &[]).unwrap());
            result.insert(
                "browser_events",
                call("getBrowserEventsToDispatch", &[]).unwrap(),
            );
            call("reset", &[]).unwrap();
            result.insert(
                "after_reset",
                Value::Array(php_array![
                    call("getEventsToEmit", &[]).unwrap(),
                    call("getBrowserEventsToDispatch", &[]).unwrap(),
                ]),
            );
        }
        Err(thrown) => {
            result.insert(
                "error",
                Value::Array(php_array![thrown.class.as_str(), thrown.message]),
            );
        }
    }
    result
}

#[rstest]
#[case::emit("emit")]
#[case::emit_defaults("emit_defaults")]
#[case::emit_null_component("emit_null_component")]
#[case::emit_scalar_name("emit_scalar_name")]
#[case::emit_case("emit_case")]
#[case::emit_nothing("emit_nothing")]
#[case::emit_null_name("emit_null_name")]
#[case::emit_array_name("emit_array_name")]
#[case::emit_text_data("emit_text_data")]
#[case::emit_array_component("emit_array_component")]
#[case::emit_up("emit_up")]
#[case::emit_up_defaults("emit_up_defaults")]
#[case::emit_self("emit_self")]
#[case::emit_self_defaults("emit_self_defaults")]
#[case::emit_self_extra("emit_self_extra")]
#[case::emit_self_null_data("emit_self_null_data")]
#[case::browser("browser")]
#[case::browser_defaults("browser_defaults")]
#[case::browser_nothing("browser_nothing")]
#[case::browser_text_payload("browser_text_payload")]
fn a_call_by_name_does_what_php_does(#[case] name: &str) {
    let cases = decode_assoc(include_bytes!("data/live_responder.json"), 512, false).unwrap();
    let case = cases.as_array().unwrap().get(&name.into()).unwrap();
    let case = case.as_array().unwrap();

    assert_eq!(*case, call_by_name(case));
}
