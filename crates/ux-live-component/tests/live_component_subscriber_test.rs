//! Port of tests/Unit/EventListener/LiveComponentSubscriberTest.php: the
//! CSRF gate of `isLiveComponentRequest()`. Upstream's container stub is a
//! container that no test asks.
//!
//! `onKernelRequest()` and `onKernelResponse()` are also checked against
//! `tests/data/live_component_subscriber.json` (recorded with
//! `scripts/record.sh live-component-subscriber`).
//!
//! Upstream: symfony/ux-live-component tests/Unit/EventListener/LiveComponentSubscriberTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the subscriber shares its container between threads (Arc)"
)]

use std::error::Error;
use std::sync::Arc;

use php_value::json::decode_assoc;
use php_value::{Handle, Object, PhpArray, Thrown, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::{RequestEvent, ResponseEvent};
use symfony_http_kernel::exception::{HttpException, Throwable, class_of};
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};
use symfony_ux_live_component::event_listener::live_component_subscriber::{
    LiveComponentContainer, LiveComponentSubscriber,
};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::mounted_component::MountedComponentHandle;

/// `$this->createStub(ContainerInterface::class)`.
struct StubContainer;

impl LiveComponentContainer for StubContainer {
    fn metadata_for(&self, _name: &str) -> Result<ComponentMetadata, Thrown> {
        unreachable!("isLiveComponentRequest() does not ask the container")
    }

    fn get(&self, _name: &str) -> Result<Object, Thrown> {
        unreachable!("isLiveComponentRequest() does not ask the container")
    }

    fn render(&self, _mounted: &MountedComponentHandle) -> Result<Vec<u8>, Thrown> {
        unreachable!("isLiveComponentRequest() does not ask the container")
    }

    fn render_root_element(&self, _mounted: &MountedComponentHandle) -> Result<Vec<u8>, Thrown> {
        unreachable!("isLiveComponentRequest() does not ask the container")
    }

    fn is_action_allowed(&self, _component: &Object, _action: &str) -> Result<bool, Thrown> {
        unreachable!("isLiveComponentRequest() does not ask the container")
    }

    fn pre_re_render_methods(&self, _component: &Object) -> Result<Vec<String>, Thrown> {
        unreachable!("isLiveComponentRequest() does not ask the container")
    }

    fn hydrate(
        &self,
        _component: &Object,
        _props: PhpArray,
        _updated: &PhpArray,
        _name: &str,
        _props_from_parent: PhpArray,
    ) -> Result<ComponentAttributes, Thrown> {
        unreachable!("isLiveComponentRequest() does not ask the container")
    }
}

/// `new LiveComponentSubscriber($container, $testMode)`.
fn subscriber(test_mode: bool) -> LiveComponentSubscriber {
    LiveComponentSubscriber::new(Arc::new(StubContainer), test_mode)
}

/// `new Request()` with the `_live_component` attribute (unless `None`)
/// and `headers`.
fn request(live_component: Option<&str>, headers: &[(&str, &str)]) -> RequestHandle {
    let mut request = Request::create("/").unwrap();
    if let Some(name) = live_component {
        request
            .attributes_mut()
            .set("_live_component", Value::from(name));
    }
    for (name, value) in headers {
        request
            .headers_mut()
            .set(name.as_bytes(), *value, true)
            .unwrap();
    }
    Handle::new(request)
}

/// `callIsLiveComponentRequest($subscriber, $request)`.
fn is_live(subscriber: &LiveComponentSubscriber, request: &RequestHandle) -> bool {
    subscriber.is_live_component_request(request).unwrap()
}

const MAIN_REQUEST: i64 = 1;
const SUB_REQUEST: i64 = 2;

const ACCEPT: (&str, &str) = ("Accept", "application/vnd.live-component+html");
const XHR: (&str, &str) = ("X-Requested-With", "XMLHttpRequest");

#[rstest]
fn testDefaultConstructedSubscriberRejectsRequestWithoutAcceptHeader() {
    let request = request(Some("some_component"), &[]);

    assert!(
        !is_live(&subscriber(false), &request),
        "Default-constructed subscriber must enforce the Accept-header CSRF check (testMode must default to false)."
    );
}

#[rstest]
fn testDefaultConstructedSubscriberAcceptsRequestWithProperAcceptHeader() {
    let request = request(Some("some_component"), &[ACCEPT, XHR]);

    assert!(is_live(&subscriber(false), &request));
}

#[rstest]
fn testTestModeBypassesAcceptHeaderCheck() {
    let request = request(Some("some_component"), &[]);

    assert!(
        is_live(&subscriber(true), &request),
        "When testMode is explicitly true the Accept-header check is bypassed."
    );
}

#[rstest]
#[case::accept_header_only_is_not_enough_csrf_bypass_closed(&[ACCEPT], false)]
#[case::x_requested_with_only_without_correct_accept_is_rejected(&[XHR], false)]
#[case::both_headers_present_accepts_the_request(&[ACCEPT, XHR], true)]
#[case::wrong_x_requested_with_value_is_rejected(
    &[ACCEPT, ("X-Requested-With", "something-else")],
    false
)]
fn testProductionGateRequiresNonSafelistedHeader(
    #[case] headers: &[(&str, &str)],
    #[case] expected: bool,
) {
    let request = request(Some("some-component"), headers);

    assert_eq!(expected, is_live(&subscriber(false), &request));
}

#[rstest]
fn testRequestWithoutLiveComponentAttributeIsRejected() {
    let request = request(None, &[ACCEPT, XHR]);

    assert!(!is_live(&subscriber(false), &request));
}

/// The recorded case `name` of
/// `tests/data/live_component_subscriber.json` (recorded with
/// `scripts/record.sh live-component-subscriber`).
fn recorded(name: &str) -> PhpArray {
    let Value::Array(cases) = decode_assoc(
        include_bytes!("data/live_component_subscriber.json"),
        512,
        false,
    )
    .unwrap() else {
        unreachable!("the recording is an object")
    };
    match cases.get(&name.into()) {
        Some(Value::Array(case)) => case.clone(),
        other => panic!("no recorded case {name}: {other:?}"),
    }
}

/// The recorder's `ComponentFactory` stub: `live_one`, `live_two`
/// (`default_action: 'render()'`) and `twig_only` (not live).
struct RecorderContainer;

impl LiveComponentContainer for RecorderContainer {
    fn metadata_for(&self, name: &str) -> Result<ComponentMetadata, Thrown> {
        Ok(ComponentMetadata::new(match name {
            "live_one" => php_array![
                "key" => "live_one", "class" => "App\\LiveOne",
                "service_id" => "app.live_one", "live" => true,
            ],
            "live_two" => php_array![
                "key" => "live_two", "class" => "App\\LiveTwo",
                "service_id" => "app.live_two", "live" => true,
                "default_action" => "render()",
            ],
            "twig_only" => php_array![
                "key" => "twig_only", "class" => "App\\TwigOnly",
                "service_id" => "app.twig_only",
            ],
            _ => {
                return Err(Thrown::new(
                    "InvalidArgumentException",
                    format!("Unknown component \"{name}\"."),
                    0,
                ));
            }
        }))
    }

    fn get(&self, _name: &str) -> Result<Object, Thrown> {
        unreachable!("the recorded cases do not create components")
    }

    fn render(&self, _mounted: &MountedComponentHandle) -> Result<Vec<u8>, Thrown> {
        unreachable!("the recorded cases do not render")
    }

    fn render_root_element(&self, _mounted: &MountedComponentHandle) -> Result<Vec<u8>, Thrown> {
        unreachable!("the recorded cases do not render")
    }

    fn is_action_allowed(&self, _component: &Object, _action: &str) -> Result<bool, Thrown> {
        unreachable!("the recorded cases do not render")
    }

    fn pre_re_render_methods(&self, _component: &Object) -> Result<Vec<String>, Thrown> {
        unreachable!("the recorded cases do not render")
    }

    fn hydrate(
        &self,
        _component: &Object,
        _props: PhpArray,
        _updated: &PhpArray,
        _name: &str,
        _props_from_parent: PhpArray,
    ) -> Result<ComponentAttributes, Thrown> {
        unreachable!("the recorded cases do not hydrate")
    }
}

/// The recorder's kernel, which no case calls.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        unreachable!("the subscriber does not call the kernel")
    }
}

/// The recorder's `$request($component, $method, $attributes, $xhr)`.
fn live_request(
    component: Option<&str>,
    method: &str,
    attributes: &[(&str, &str)],
    xhr: bool,
) -> RequestHandle {
    let mut request = Request::create("/_components/x").unwrap();
    request.set_method(method);
    if let Some(name) = component {
        request
            .attributes_mut()
            .set("_live_component", Value::from(name));
    }
    for (key, value) in attributes {
        request.attributes_mut().set(key, Value::from(*value));
    }
    let request = Handle::new(request);
    if xhr {
        for (name, value) in [ACCEPT, XHR] {
            request.with_mut(|r| r.headers_mut().set(name.as_bytes(), value, true).unwrap());
        }
    }
    request
}

/// The recorder's `$onRequest($request, $testMode)`: the attributes the
/// subscriber set, or its exception.
fn on_request(request: &RequestHandle, test_mode: bool) -> PhpArray {
    let subscriber = LiveComponentSubscriber::new(Arc::new(RecorderContainer), test_mode);
    let kernel: KernelRef = Arc::new(StubKernel);
    let event = RequestEvent::new(kernel, request.clone(), Some(MAIN_REQUEST));
    if let Err(e) = subscriber.on_kernel_request(&event) {
        let http = e.downcast_ref::<HttpException>().unwrap();
        let previous = Error::source(http)
            .and_then(|p| p.downcast_ref::<Thrown>())
            .map_or(Value::Null, |p| Value::from(p.class.as_str()));
        return php_array![
            "exception" => php_array![
                "class" => class_of(&*e),
                "message" => e.to_string(),
                "status" => http.get_status_code(),
                "headers" => http.get_headers().clone(),
                "previous" => previous,
            ],
        ];
    }
    let mut attributes = PhpArray::new();
    for key in [
        "_controller",
        "_component_name",
        "_component_default_action",
    ] {
        request.with(|r| {
            if r.attributes().has(key) {
                attributes.insert(key, r.attributes().get(key, Value::Null));
            }
        });
    }
    php_array!["attributes" => attributes]
}

#[rstest]
#[case::request_not_live("request_not_live", None, "GET", &[], true, false)]
#[case::request_no_xhr("request_no_xhr", Some("live_one"), "GET", &[], false, false)]
#[case::request_has_controller(
    "request_has_controller", Some("live_one"), "GET", &[("_controller", "set.before")], true, true
)]
#[case::request_default_action("request_default_action", Some("live_one"), "GET", &[], true, false)]
#[case::request_custom_default_action(
    "request_custom_default_action", Some("live_two"), "GET", &[], true, false
)]
#[case::request_unknown_component("request_unknown_component", Some("nope"), "GET", &[], true, false)]
#[case::request_not_a_live_component(
    "request_not_a_live_component", Some("twig_only"), "GET", &[], true, false
)]
#[case::request_action_get(
    "request_action_get", Some("live_one"), "GET", &[("_live_action", "save")], true, false
)]
#[case::request_action_post(
    "request_action_post", Some("live_one"), "POST", &[("_live_action", "save")], true, false
)]
fn on_kernel_request_as_php(
    #[case] name: &str,
    #[case] component: Option<&str>,
    #[case] method: &str,
    #[case] attributes: &[(&str, &str)],
    #[case] xhr: bool,
    #[case] test_mode: bool,
) {
    let request = live_request(component, method, attributes, xhr);

    assert_eq!(recorded(name), on_request(&request, test_mode));
}

/// The recorder's `$redirect()`: a 302 to `/target` with `X-Custom`.
fn redirect() -> ResponseHandle {
    let headers = ResponseHeaderBag::new([("Location", "/target"), ("X-Custom", "kept")]).unwrap();
    Handle::new(Response::new(Some("redirecting"), 302, headers).unwrap())
}

/// The recorder's `$onResponse(...)`, without the content of a response
/// the subscriber keeps (the recorder's is a `RedirectResponse` page).
fn on_response(
    request: &RequestHandle,
    response: ResponseHandle,
    test_mode: bool,
    request_type: i64,
) -> PhpArray {
    let subscriber = LiveComponentSubscriber::new(Arc::new(RecorderContainer), test_mode);
    let kernel: KernelRef = Arc::new(StubKernel);
    let original = response.clone();
    let mut event = ResponseEvent::new(kernel, request.clone(), request_type, response, None);
    subscriber.on_kernel_response(&mut event).unwrap();
    let response = event.get_response().clone();
    let header = |r: &Response, key: &str| {
        r.headers()
            .get(key, None)
            .map_or(Value::Null, Value::String)
    };
    response.with(|r| {
        let mut array = php_array![
            "status" => r.get_status_code(),
            "location" => header(r, "Location"),
            "x_live_redirect" => header(r, "X-Live-Redirect"),
            "x_custom" => header(r, "X-Custom"),
        ];
        if !original.same(&response) {
            array.insert(
                "content",
                r.get_content()
                    .cloned()
                    .map_or(Value::Bool(false), Value::String),
            );
        }
        array
    })
}

/// A recorded response, without the content of a response the
/// subscriber keeps.
fn recorded_response(name: &str, kept: bool) -> PhpArray {
    let Some(Value::Array(mut response)) = recorded(name).get(&"response".into()).cloned() else {
        panic!("no recorded response for {name}")
    };
    if kept {
        response.remove(&"content".into());
    }
    let mut ordered = PhpArray::new();
    for key in [
        "status",
        "location",
        "x_live_redirect",
        "x_custom",
        "content",
    ] {
        if let Some(value) = response.get(&key.into()) {
            ordered.insert(key, value.clone());
        }
    }
    ordered
}

#[rstest]
#[case::response_redirect(
    "response_redirect",
    Some("live_one"),
    true,
    false,
    MAIN_REQUEST,
    false
)]
#[case::response_redirect_sub_request(
    "response_redirect_sub_request",
    Some("live_one"),
    true,
    false,
    SUB_REQUEST,
    true
)]
#[case::response_redirect_test_mode_no_accept(
    "response_redirect_test_mode_no_accept",
    Some("live_one"),
    false,
    true,
    MAIN_REQUEST,
    true
)]
#[case::response_redirect_test_mode_accept(
    "response_redirect_test_mode_accept",
    Some("live_one"),
    true,
    true,
    MAIN_REQUEST,
    false
)]
#[case::response_not_live("response_not_live", None, true, false, MAIN_REQUEST, true)]
fn on_kernel_response_as_php(
    #[case] name: &str,
    #[case] component: Option<&str>,
    #[case] xhr: bool,
    #[case] test_mode: bool,
    #[case] request_type: i64,
    #[case] kept: bool,
) {
    let request = live_request(component, "POST", &[], xhr);

    assert_eq!(
        recorded_response(name, kept),
        on_response(&request, redirect(), test_mode, request_type)
    );
}

#[rstest]
fn on_kernel_response_not_redirect_as_php() {
    let request = live_request(Some("live_one"), "POST", &[], true);
    let ok = Handle::new(Response::new(Some("ok"), 200, ResponseHeaderBag::empty()).unwrap());

    assert_eq!(
        recorded_response("response_not_redirect", true),
        on_response(&request, ok, false, MAIN_REQUEST)
    );
}
