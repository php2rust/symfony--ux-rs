//! tests/Functional/LiveResponseNoRenderTest.php: an action that returns
//! `LiveResponse::noRender()`, through the test kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/LiveResponseNoRenderTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use std::sync::atomic::Ordering;

use php_value::json::decode_assoc;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_ux_live_component::test::test_live_component::TestLiveComponent;

use crate::browser::Browser;
use crate::interacts_with_live_components_test::{Case, call, property, render};
use crate::kernel_components::NO_RENDER_PRE_RE_RENDER_CALLS;

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\LiveResponseNoRenderTest";

/// The selector of the component's root element.
const LIVE: &str = "[data-controller=\"live\"]";

/// `setUp()`, and the props of a new `$name` component.
fn dehydrated(name: &str) -> (Browser, PhpArray) {
    // after the browser, which holds the kernel for this test only
    let browser = Browser::new(CLASS);
    NO_RENDER_PRE_RE_RENDER_CALLS.store(0, Ordering::SeqCst);
    let props = browser.dehydrate_component(&browser.mount_component(name, PhpArray::new()));
    browser.throw_exceptions();
    (browser, props)
}

/// `postAction($action)`.
fn post_action(action: &str) -> Browser {
    let (browser, props) = dehydrated("no_render_component");
    browser.post_props(
        &format!("/_components/no_render_component/{action}"),
        &props,
    );
    browser
}

/// `postBatch($actions)`.
fn post_batch(actions: [&str; 2]) -> Browser {
    let (browser, props) = dehydrated("no_render_component");
    let actions = actions.map(|name| Value::Array(php_array! { "name" => name }));
    browser.post_json(
        "/_components/no_render_component/_batch",
        &php_array! { "props" => props, "actions" => Value::Array(PhpArray::list(actions)) },
        PhpArray::new(),
    );
    browser
}

/// `json_decode($element->attr($name), true)`.
fn json_attr(browser: &Browser, name: &str) -> Value {
    let element = browser.crawler().filter(LIVE).expect("filter");
    let value = element.attr(name, None).expect("attr").expect(name);
    decode_assoc(value.as_bytes(), 512, false).expect("json_decode")
}

#[test]
fn testNoRenderAnswersWithOnlyTheRootElementAndTheNoRenderHeader() {
    let browser = post_action("increment");
    let content = browser.content();

    browser
        .assert_status(200)
        .assert_header_equals("X-Live-No-Render", Some("1"))
        .assert_header_equals("Content-Type", Some("application/vnd.live-component+html"))
        .assert_not_contains("Count:");
    // #^<div data-controller="live" data-live-name-value="no_render_component" [^>]*></div>$#
    let attributes = content
        .strip_prefix("<div data-controller=\"live\" data-live-name-value=\"no_render_component\" ")
        .and_then(|rest| rest.trim_end_matches('\n').strip_suffix("></div>"));
    assert!(
        attributes.is_some_and(|attributes| !attributes.contains('>')),
        "{content}"
    );
}

#[test]
fn testNoRenderSendsTheNewPropsWithAValidChecksum() {
    let browser = post_action("increment");
    let props = browser.live_props(LIVE);

    assert_eq!(Some(&Value::Int(1)), props.get(&Key::from("count")));
    browser
        .post_props(
            "/_components/no_render_component/incrementAndRender",
            &props,
        )
        .assert_status(200)
        .assert_see("Count: 2");
}

#[test]
fn testNoRenderCarriesLiveAndBrowserEvents() {
    let browser = post_action("incrementWithEvents");

    let emit = json_attr(&browser, "data-live-events-to-emit-value");
    let expected = php_array![php_array! {
        "event" => "countIncremented",
        "data" => php_array! { "count" => 1 },
        "target" => Value::Null,
        "componentName" => Value::Null,
    }];
    assert!(Value::Array(expected).identical(&emit), "{emit:?}");
    let dispatch = json_attr(&browser, "data-live-events-to-dispatch-value");
    let expected = php_array![php_array! {
        "event" => "count:incremented",
        "payload" => php_array! { "count" => 1 },
    }];
    assert!(Value::Array(expected).identical(&dispatch), "{dispatch:?}");
}

#[test]
fn testNoRenderStillRunsThePreReRenderHooks() {
    let _browser = post_action("increment");

    assert_eq!(1, NO_RENDER_PRE_RE_RENDER_CALLS.load(Ordering::SeqCst));
}

#[test]
fn testNoRenderStillUpdatesTheLiveUrl() {
    let (browser, props) = dehydrated("no_render_component");

    browser
        .post_with_server(
            "/_components/no_render_component/increment",
            &props,
            None,
            php_array! { "HTTP_X_LIVE_URL" => "/" },
        )
        .assert_status(200)
        .assert_header_equals("X-Live-No-Render", Some("1"))
        .assert_header_equals("X-Live-Url", Some("/?count=1"));
}

#[test]
fn testNoRenderFromTheDefaultActionIsRejected() {
    let (browser, props) = dehydrated("no_render_from_default_action");

    let error = browser.post_props_error("/_components/no_render_from_default_action", &props);

    assert_eq!("LogicException", error.class());
    assert!(
        error
            .message()
            .contains("cannot be returned from the default action"),
        "{error:?}"
    );
}

#[test]
fn testABatchSkipsTheRenderWhenEveryActionAsksForIt() {
    let browser = post_batch(["increment", "increment"]);

    browser
        .assert_header_equals("X-Live-No-Render", Some("1"))
        .assert_not_contains("Count:");
    assert_eq!(
        Some(&Value::Int(2)),
        browser.live_props(LIVE).get(&Key::from("count"))
    );
}

#[test]
fn testABatchRendersWhenOneActionDoesNotSkipTheRender() {
    post_batch(["increment", "incrementAndRender"])
        .assert_status(200)
        .assert_header_equals("X-Live-No-Render", None)
        .assert_see("Count: 2");
}

#[test]
fn testABatchKeepsAnEarlierDownloadAndRendersWhenALaterActionSkipsTheRender() {
    post_batch(["incrementAndDownload", "increment"])
        .assert_status(200)
        .assert_header_equals("X-Live-No-Render", None)
        .assert_header_equals("X-Live-Download-Url", Some("/downloads/report.csv"))
        .assert_see("Count: 2");
}

#[test]
fn testABatchKeepsALaterDownloadAndRendersWhenAnEarlierActionSkipsTheRender() {
    post_batch(["increment", "incrementAndDownload"])
        .assert_status(200)
        .assert_header_equals("X-Live-No-Render", None)
        .assert_header_equals("X-Live-Download-Url", Some("/downloads/report.csv"))
        .assert_see("Count: 2");
}

#[test]
fn testTestLiveComponentKeepsWorkingAfterASkippedRender() {
    let case = Case::new();
    let mut component = case.create("no_render_component", PhpArray::new());

    call(&mut component, "incrementWithEvents");

    assert!(!render(&mut component).contains("Count:"));
    assert_eq!(Value::Int(1), property(&mut component, "count"));
    let rendered = component.render().expect("render");
    let event = TestLiveComponent::get_emitted_event(&rendered, "countIncremented")
        .expect("getEmittedEvent()")
        .expect("the event");
    let data = Value::Array(php_array! { "count" => 1 });
    assert_eq!(Some(&data), event.get(&Key::from("data")));

    call(&mut component, "incrementAndRender");

    assert!(render(&mut component).contains("Count: 2"));
}
