//! tests/Functional/LiveResponderTest.php: a component action that emits
//! an event or dispatches a browser event, through the test kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/LiveResponderTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::json::decode_assoc;
use php_value::{PhpArray, Value, php_array};

use crate::browser::Browser;

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\LiveResponderTest";

#[test]
fn testComponentCanEmitEvents() {
    let browser = Browser::new(CLASS);
    let component = browser.mount_component("component_with_emit", PhpArray::new());
    let props = browser.dehydrate_component(&component);

    browser
        .throw_exceptions()
        .post_props("/_components/component_with_emit/actionThatEmits", &props)
        .assert_successful()
        .assert_see("Event: event1")
        .assert_see("Data: {\"foo\":\"bar\",\"bar\":\"foo\"}");
}

#[test]
fn testComponentCanDispatchBrowserEvents() {
    let browser = Browser::new(CLASS);
    let component = browser.mount_component("component_with_emit", PhpArray::new());
    let props = browser.dehydrate_component(&component);

    let crawler = browser
        .throw_exceptions()
        .post_props(
            "/_components/component_with_emit/actionThatDispatchesABrowserEvent",
            &props,
        )
        .assert_successful()
        .assert_see("Event: browser-event")
        .assert_see("Payload: {\"fooKey\":\"barVal\",\"barKey\":\"fooVal\"}")
        .crawler();

    let div = crawler.filter("div").expect("filter");
    let browser_dispatch = div
        .attr("data-live-events-to-dispatch-value", None)
        .expect("attr");
    let browser_dispatch = browser_dispatch.expect("data-live-events-to-dispatch-value");
    let browser_dispatch_data =
        decode_assoc(browser_dispatch.as_bytes(), 512, false).expect("json_decode");
    let expected = php_array![php_array! {
        "event" => "browser-event",
        "payload" => php_array! { "fooKey" => "barVal", "barKey" => "fooVal" },
    }];
    assert!(
        Value::Array(expected).identical(&browser_dispatch_data),
        "{browser_dispatch_data:?}"
    );
}
