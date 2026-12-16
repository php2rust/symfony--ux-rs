//! Port of `NativeListenerTest`: the `_ux_is_native` request attribute.
//!
//! Upstream: symfony/ux-native tests/EventListener/NativeListenerTest.php

use php_value::{Handle, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_ux_native::event_listener::native_listener::{NATIVE_ATTRIBUTE, NativeListener};

use crate::support::{MAIN_REQUEST, create_request_event};

/// `Request::create('/', server: ['HTTP_USER_AGENT' => $userAgent])`.
fn request_with_user_agent(user_agent: &str) -> Handle<Request> {
    Handle::new(
        Request::create_with(
            "/",
            Create {
                server: php_array!["HTTP_USER_AGENT" => user_agent],
                ..Create::default()
            },
        )
        .expect("request"),
    )
}

/// `$request->attributes->get(NativeListener::NATIVE_ATTRIBUTE)`.
fn native_attribute(request: &Handle<Request>) -> Value {
    request.with(|request| request.attributes().get(NATIVE_ATTRIBUTE, Value::Null))
}

/// `onKernelRequest()` on a main request event for `request`.
fn listen(request: &Handle<Request>) {
    let listener = NativeListener;
    let event = create_request_event(request, MAIN_REQUEST);
    listener.on_kernel_request(&event);
}

#[rstest]
fn testSetsNativeAttributeToTrueWithHotwireNativeUserAgent() {
    let request = request_with_user_agent("Hotwire Native");

    listen(&request);

    assert_eq!(Value::Bool(true), native_attribute(&request));
}

#[rstest]
fn testSetsNativeAttributeToTrueWithHotwireNativeInLongerUserAgent() {
    let request = request_with_user_agent("Turbo Native iOS; Hotwire Native Android");

    listen(&request);

    assert_eq!(Value::Bool(true), native_attribute(&request));
}

#[rstest]
fn testSetsNativeAttributeToFalseWithStandardUserAgent() {
    let request = request_with_user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)");

    listen(&request);

    assert_eq!(Value::Bool(false), native_attribute(&request));
}

#[rstest]
fn testSetsNativeAttributeToFalseWithEmptyUserAgent() {
    let request = Handle::new(Request::create("/").expect("request"));
    request.with_mut(|request| request.headers_mut().remove("User-Agent"));

    listen(&request);

    assert_eq!(Value::Bool(false), native_attribute(&request));
}
