//! Upstream: symfony/ux-turbo tests/TurboFrameRequestTest.php

use php_value::{Handle, PhpString};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_turbo::turbo_frame::TurboFrame;

/// `createTurboFrame($request)`.
fn create_turbo_frame(request: Request) -> TurboFrame {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(request));
    TurboFrame::new(request_stack)
}

/// `Request::create('/')`.
fn request() -> Request {
    Request::create("/").unwrap()
}

/// `Request::create('/')` with the `Turbo-Frame: my_frame` header.
fn frame_request() -> Request {
    let mut request = request();
    request
        .headers_mut()
        .set(b"Turbo-Frame", "my_frame", true)
        .unwrap();
    request
}

#[test]
fn testIsRequestReturnsFalseWithoutHeader() {
    assert!(!create_turbo_frame(request()).is_frame_request());
}

#[test]
fn testIsRequestReturnsTrueWithHeader() {
    assert!(create_turbo_frame(frame_request()).is_frame_request());
}

#[test]
fn testGetRequestIdReturnsNullWithoutHeader() {
    assert_eq!(None, create_turbo_frame(request()).get_request_id());
}

#[test]
fn testGetRequestIdReturnsFrameId() {
    assert_eq!(
        Some(PhpString::from("my_frame")),
        create_turbo_frame(frame_request()).get_request_id()
    );
}

#[test]
fn testGetRequestIdReturnsNullWithNoCurrentRequest() {
    let turbo_frame = TurboFrame::new(RequestStack::default());
    assert_eq!(
        (None, false),
        (turbo_frame.get_request_id(), turbo_frame.is_frame_request())
    );
}
