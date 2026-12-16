//! Port of `NativeExtensionTest`: `isNative()` and the `ux_is_native`
//! function.
//!
//! Upstream: symfony/ux-native tests/Twig/NativeExtensionTest.php

use php_value::{Handle, Value};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_native::event_listener::native_listener::NATIVE_ATTRIBUTE;
use symfony_ux_native::twig::native_extension::NativeExtension;
use twig::TwigCallable;
use twig::extension::Extension;

/// `createExtension($request)`.
fn create_extension(request: Option<Request>) -> NativeExtension {
    let request_stack = RequestStack::new(request.map(Handle::new));
    NativeExtension::new(request_stack)
}

/// `Request::create('/')` with the native attribute set to `value`.
fn request_with_attribute(value: bool) -> Request {
    let mut request = Request::create("/").expect("request");
    request
        .attributes_mut()
        .set(NATIVE_ATTRIBUTE, Value::Bool(value));
    request
}

#[rstest]
fn testIsNativeReturnsTrueWhenAttributeIsTrue() {
    let extension = create_extension(Some(request_with_attribute(true)));

    assert!(extension.is_native());
}

#[rstest]
fn testIsNativeReturnsFalseWhenAttributeIsFalse() {
    let extension = create_extension(Some(request_with_attribute(false)));

    assert!(!extension.is_native());
}

#[rstest]
fn testIsNativeReturnsFalseWhenNoRequest() {
    let extension = create_extension(None);

    assert!(!extension.is_native());
}

#[rstest]
fn testIsNativeReturnsFalseWhenAttributeNotSet() {
    let extension = create_extension(Some(Request::create("/").expect("request")));

    assert!(!extension.is_native());
}

#[rstest]
fn testGetFunctionsRegistersUxIsNative() {
    let extension = create_extension(None);

    let functions = extension.functions();
    let mut function_names = functions.iter().map(TwigCallable::name);

    assert!(function_names.any(|name| name == b"ux_is_native"));
}
