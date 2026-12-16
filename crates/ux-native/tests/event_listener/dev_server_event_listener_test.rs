//! Port of `DevServerEventListenerTest`: the configurations served as
//! JSON in debug.
//!
//! `assertInstanceOf(JsonResponse::class, $response)`: symfony-rs's
//! request event holds a `Response`, which does not keep the
//! `JsonResponse` class (see README.md); the test checks what a
//! `JsonResponse` sets instead, its `Content-Type: application/json`.
//!
//! Upstream: symfony/ux-native tests/EventListener/DevServerEventListenerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the builder shares its configurations (Arc), as PHP shares objects"
)]

use std::env;
use std::sync::Arc;

use php_value::json::decode_assoc;
use php_value::{Handle, Key, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_ux_native::event_listener::dev_server_event_listener::DevServerEventListener;
use symfony_ux_native::{Configuration, ConfigurationBuilder, Rule};

use crate::support::{MAIN_REQUEST, SUB_REQUEST, create_request_event};

/// `new ConfigurationBuilder(sys_get_temp_dir())`.
fn builder() -> Arc<ConfigurationBuilder> {
    Arc::new(ConfigurationBuilder::new(
        env::temp_dir().to_string_lossy().into_owned(),
    ))
}

/// `Request::create($uri)`.
fn request(uri: &str) -> Handle<Request> {
    Handle::new(Request::create(uri).expect("request"))
}

#[rstest]
fn testServesConfigurationForMatchingPath() {
    let builder = builder();
    builder.add(
        "/config/ios_v1.json",
        Arc::new(Configuration::new(
            Some(php_array!["use_local_db" => true]),
            Some(vec![Rule::new(
                Some(php_array![".*"]),
                Some(php_array!["context" => "default"]),
            )]),
        )),
    );
    let listener = DevServerEventListener::new(builder);
    let mut event = create_request_event(&request("/config/ios_v1.json"), MAIN_REQUEST);

    listener
        .on_kernel_request(&mut event)
        .expect("onKernelRequest");

    assert!(event.has_response());
    let response = event.get_response().expect("response").clone();
    let (content_type, content) = response.with(|response| {
        (
            response.headers().get("Content-Type", None),
            response.get_content().cloned().unwrap_or_default(),
        )
    });
    assert_eq!(
        Some("application/json"),
        content_type.as_ref().map(|s| s.to_str().expect("UTF-8"))
    );
    let data = decode_assoc(content.as_bytes(), 512, false).expect("JSON");
    let settings = data
        .as_array()
        .and_then(|data| data.get(&Key::from("settings")))
        .cloned();
    assert_eq!(
        Some(Value::Array(php_array!["use_local_db" => true])),
        settings
    );
    assert!(event.is_propagation_stopped());
}

#[rstest]
fn testDoesNothingForNonMatchingPath() {
    let builder = builder();
    builder.add(
        "/config/ios_v1.json",
        Arc::new(Configuration::new(
            Some(php_array!["use_local_db" => true]),
            None,
        )),
    );
    let listener = DevServerEventListener::new(builder);
    let mut event = create_request_event(&request("/config/unknown.json"), MAIN_REQUEST);

    listener
        .on_kernel_request(&mut event)
        .expect("onKernelRequest");

    assert!(!event.has_response());
    assert!(!event.is_propagation_stopped());
}

#[rstest]
fn testIgnoresSubRequests() {
    let builder = builder();
    builder.add(
        "/config/ios_v1.json",
        Arc::new(Configuration::new(
            Some(php_array!["use_local_db" => true]),
            None,
        )),
    );
    let listener = DevServerEventListener::new(builder);
    let mut event = create_request_event(&request("/config/ios_v1.json"), SUB_REQUEST);

    listener
        .on_kernel_request(&mut event)
        .expect("onKernelRequest");

    assert!(!event.has_response());
    assert!(!event.is_propagation_stopped());
}
