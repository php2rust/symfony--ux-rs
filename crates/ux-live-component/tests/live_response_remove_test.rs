//! tests/Functional/LiveResponseRemoveTest.php: an action that returns
//! `LiveResponse::remove()`, through the test kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/LiveResponseRemoveTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use std::sync::atomic::Ordering;

use php_value::json::decode_assoc;
use php_value::{PhpArray, Value, php_array};

use crate::browser::Browser;
use crate::kernel_components::PRE_RE_RENDER_CALLS;

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\LiveResponseRemoveTest";

/// `setUp()` and `postAction($action)`.
fn post_action(action: &str) -> Browser {
    // after the browser, which holds the kernel for this test only
    let browser = Browser::new(CLASS);
    PRE_RE_RENDER_CALLS.store(0, Ordering::SeqCst);
    let props =
        browser.dehydrate_component(&browser.mount_component("remove_component", PhpArray::new()));
    browser
        .throw_exceptions()
        .post_props(&format!("/_components/remove_component/{action}"), &props);
    browser
}

/// `json_decode($element->attr($name), true)`.
fn json_attr(browser: &Browser, name: &str) -> Value {
    let element = browser
        .crawler()
        .filter("[data-controller~=\"live\"]")
        .expect("filter");
    let value = element.attr(name, None).expect("attr").expect(name);
    decode_assoc(value.as_bytes(), 512, false).expect("json_decode")
}

#[test]
fn testRemoveAnswersWithRenderedHtmlAndTheRemoveHeader() {
    let browser = post_action("dismiss");

    assert_eq!(200, browser.status());
    assert_eq!(Some("1".to_owned()), browser.header("X-Live-Remove"));
    assert_eq!(
        Some("application/vnd.live-component+html".to_owned()),
        browser.header("Content-Type")
    );
    assert!(browser.content().contains("Count: 1"));
}

#[test]
fn testRemoveRendersAndRunsTheHooks() {
    let _browser = post_action("dismiss");

    assert_eq!(1, PRE_RE_RENDER_CALLS.load(Ordering::SeqCst));
}

#[test]
fn testRemoveCarriesLiveAndBrowserEventsInTheRenderedHtml() {
    let browser = post_action("dismissWithEvents");

    let emit = json_attr(&browser, "data-live-events-to-emit-value");
    let expected = php_array![php_array! {
        "event" => "componentRemoved",
        "data" => php_array! { "id" => 42 },
        "target" => Value::Null,
        "componentName" => Value::Null,
    }];
    assert!(Value::Array(expected).identical(&emit), "{emit:?}");
    let dispatch = json_attr(&browser, "data-live-events-to-dispatch-value");
    let expected = php_array![php_array! {
        "event" => "component:removed",
        "payload" => php_array! { "id" => 42 },
    }];
    assert!(Value::Array(expected).identical(&dispatch), "{dispatch:?}");
}

#[test]
fn testAnOrdinaryActionStillRendersAndRunsTheHooks() {
    let browser = post_action("keep");

    assert_eq!(200, browser.status());
    assert_eq!(None, browser.header("X-Live-Remove"));
    assert!(browser.content().contains("Count: 1"));
    assert_eq!(1, PRE_RE_RENDER_CALLS.load(Ordering::SeqCst));
}
