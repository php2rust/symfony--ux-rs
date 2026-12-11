//! tests/Functional/EventListener/AddLiveAttributesSubscriberTest.php:
//! the `data-live-*` attributes of rendered live components, through
//! requests to the test kernel. `testQueryStringMappingAttribute` stays
//! pending: its component has a `useSerializerForHydration` prop, and the
//! reduced test kernel has no serializer.
//!
//! Upstream: symfony/ux-live-component tests/Functional/EventListener/AddLiveAttributesSubscriberTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::Value;
use php_value::json::decode_assoc;
use serde_json::{Value as Json, json};
use symfony_dom_crawler::Crawler;

use crate::browser::Browser;

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Functional\\EventListener\\AddLiveAttributesSubscriberTest";

/// The deterministic id of the `todo_item` components in `todo_list.html.twig`.
/// If that template changes, this will need to be updated.
pub const TODO_ITEM_DETERMINISTIC_PREFIX: &str = "live-1715058793-";
pub const TODO_ITEM_DETERMINISTIC_PREFIX_EMBEDDED: &str = "live-2285361477-";

/// `$crawler->attr($name)`.
fn attr(crawler: &Crawler, name: &str) -> Option<String> {
    crawler.attr(name, None).expect("attr")
}

/// `json_decode($crawler->attr($name), true)`.
fn json_attr(crawler: &Crawler, name: &str) -> Json {
    serde_json::from_str(&attr(crawler, name).expect(name)).expect("json")
}

/// `->visit($url)->assertSuccessful()->crawler()->filter($selector)`.
fn visit(browser: &Browser, url: &str, selector: &str) -> Crawler {
    browser
        .visit(url)
        .assert_successful()
        .crawler()
        .filter(selector)
        .expect("filter")
}

#[test]
fn testInitLiveComponent() {
    let browser = Browser::new(CLASS);
    let div = visit(
        &browser,
        "/render-template/render_component_with_writable_props",
        "div",
    );

    let props = json_attr(&div, "data-live-props-value");

    assert_eq!(Some("live"), attr(&div, "data-controller").as_deref());
    assert_eq!(
        Some("/_components/component_with_writable_props"),
        attr(&div, "data-live-url-value").as_deref()
    );
    assert_eq!(4, props.as_object().expect("props").len());
    assert_eq!(json!(5), props["max"]);
    assert_eq!(json!(1), props["count"]);
    assert!(props.get("@checksum").is_some());
    assert!(props.get("@attributes").is_some());
    assert!(props["@attributes"].get("id").is_some());
}

#[test]
fn testCanUseCustomAttributesVariableName() {
    let browser = Browser::new(CLASS);
    let div = visit(&browser, "/render-template/render_custom_attributes", "div");

    let props = json_attr(&div, "data-live-props-value");

    assert_eq!(Some("live"), attr(&div, "data-controller").as_deref());
    assert_eq!(
        Some("/_components/custom_attributes"),
        attr(&div, "data-live-url-value").as_deref()
    );
    assert!(props.get("@checksum").is_some());
}

#[test]
fn testItAddsIdAndFingerprintToChildComponent() {
    let browser = Browser::new(CLASS);
    browser.add_template_map(
        "d9bcb8935cbb4282ac5d227fc82ae782",
        "components/todo_list.html.twig",
    );

    let ul = visit(&browser, "/render-template/render_todo_list", "ul");

    let lis = ul.children(Some("li")).expect("children");
    // deterministic id: should not change, and counter should increase
    assert_eq!(
        Some(format!("{TODO_ITEM_DETERMINISTIC_PREFIX}0")),
        attr(&lis.first(), "id")
    );
    assert_eq!(
        Some(format!("{TODO_ITEM_DETERMINISTIC_PREFIX}1")),
        attr(&lis.last(), "id")
    );

    // the id attribute also needs to be part of the "props" so that it persists on renders
    let props = json_attr(&lis.first(), "data-live-props-value");
    let attributes_props = &props["@attributes"];
    assert!(attributes_props.get("id").is_some());

    // fingerprints
    // first and last both have the same length "text" input, and since "textLength"
    // is the only updateFromParent prop, they should have the same fingerprint
    assert_eq!(
        Some("7uQSVj4d4n3/RCVRkyLDCW9vLBxIAQVCEb1Rr3CJpfc="),
        attr(&lis.first(), "data-live-fingerprint-value").as_deref()
    );
    assert_eq!(
        Some("7uQSVj4d4n3/RCVRkyLDCW9vLBxIAQVCEb1Rr3CJpfc="),
        attr(&lis.last(), "data-live-fingerprint-value").as_deref()
    );
    // middle has a different fingerprint
    assert_eq!(
        Some("XSdvsiDR8VG0GFDQbOnj74XfSmfL6WrzMbSQcdIRhSs="),
        attr(&lis.eq(1), "data-live-fingerprint-value").as_deref()
    );
}

#[test]
fn testItDoesNotOverrideDataLiveIdIfSpecified() {
    let browser = Browser::new(CLASS);
    browser.add_template_map(
        "a643d58357b14c9bb077f0c00a742059",
        "components/todo_list.html.twig",
    );

    let ul = visit(
        &browser,
        "/render-template/render_todo_list_with_live_id",
        "ul",
    );

    let lis = ul.children(Some("li")).expect("children");
    // deterministic id: is not used: id was passed in manually
    assert_eq!(Some("todo-item-1"), attr(&lis.first(), "id").as_deref());
    assert_eq!(Some("todo-item-3"), attr(&lis.last(), "id").as_deref());
}

#[test]
fn testQueryStringMappingAttribute() {
    let browser = Browser::new(CLASS);
    let div = browser
        .visit("/render-template/render_component_with_url_bound_props")
        .assert_successful()
        .crawler()
        .filter("div")
        .expect("filter");

    let query_mapping = json_attr(&div, "data-live-query-mapping-value");
    let expected = json!({
        "stringProp": {"name": "stringProp"},
        "intProp": {"name": "intProp"},
        "arrayProp": {"name": "arrayProp"},
        "objectProp": {"name": "objectProp"},
        "field1": {"name": "field1"},
        "field2": {"name": "field2"},
        "maybeBoundProp": {"name": "maybeBoundProp"},
        "boundPropWithAlias": {"name": "q"},
        "boundPropWithCustomAlias": {"name": "customAlias"},
        "pathProp": {"name": "pathProp"},
        "pathPropWithAlias": {"name": "pathAlias"},
        "objectPropWithSerializerForHydration": {"name": "objectPropWithSerializerForHydration"},
        "propertyWithModifierAndAlias": {"name": "alias_p"},
        "pathPropForAnotherController": {"name": "pathPropForAnotherController"},
        "arrayPropAlias": {"name": "arr_alias"},
        "arr_field_name": {"name": "arr_field_name"},
    });

    // assertEquals() on arrays with string keys: the order does not count
    assert_eq!(expected, query_mapping);
}

#[test]
fn testAbsoluteUrl() {
    let browser = Browser::new(CLASS);
    let div = browser
        .visit("/render-template/render_with_absolute_url")
        .assert_successful()
        .assert_contains("Count: 0")
        .crawler()
        .filter("div")
        .expect("filter");

    let props = json_attr(&div, "data-live-props-value");

    assert_eq!(Some("live"), attr(&div, "data-controller").as_deref());
    assert_eq!(
        Some("http://localhost/_components/with_absolute_url"),
        attr(&div, "data-live-url-value").as_deref()
    );
    assert_eq!(3, props.as_object().expect("props").len());
    assert!(props.get("@checksum").is_some());
    assert!(props.get("@attributes").is_some());
    assert!(props["@attributes"].get("id").is_some());
    assert!(props.get("count").is_some());
    assert_eq!(json!(0), props["count"]);
}

#[test]
fn testAbsoluteUrlWithLiveQueryProp() {
    let browser = Browser::new(CLASS);
    let first = visit(
        &browser,
        "/render-template/render_with_absolute_url?count=1",
        "div",
    )
    .first();
    browser.assert_contains("Count: 1");
    let props = match decode_assoc(
        attr(&first, "data-live-props-value")
            .expect("props")
            .as_bytes(),
        512,
        false,
    ) {
        Ok(Value::Array(props)) => props,
        other => panic!("props: {other:?}"),
    };
    let div = browser
        .post_props(
            "http://localhost/_components/with_absolute_url/increase",
            &props,
        )
        .assert_contains("Count: 2")
        .crawler()
        .filter("div")
        .expect("filter");

    let props = json_attr(&div, "data-live-props-value");

    assert_eq!(Some("live"), attr(&div, "data-controller").as_deref());
    assert_eq!(
        Some("http://localhost/_components/with_absolute_url"),
        attr(&div, "data-live-url-value").as_deref()
    );
    assert_eq!(3, props.as_object().expect("props").len());
    assert!(props.get("@checksum").is_some());
    assert!(props.get("@attributes").is_some());
    assert!(props["@attributes"].get("id").is_some());
    assert!(props.get("count").is_some());
    assert_eq!(json!(2), props["count"]);
}

#[test]
fn testFetchCredentials() {
    let browser = Browser::new(CLASS);
    let div = browser
        .visit("/render-template/render_with_fetch_credentials")
        .assert_successful()
        .assert_contains("Count: 0")
        .crawler()
        .filter("div")
        .expect("filter");

    let props = json_attr(&div, "data-live-props-value");

    assert_eq!(Some("live"), attr(&div, "data-controller").as_deref());
    assert_eq!(
        Some("/_components/with_fetch_credentials"),
        attr(&div, "data-live-url-value").as_deref()
    );
    assert_eq!(
        Some("include"),
        attr(&div, "data-live-fetch-credentials-value").as_deref()
    );
    assert_eq!(3, props.as_object().expect("props").len());
    assert!(props.get("@checksum").is_some());
    assert!(props.get("@attributes").is_some());
    assert!(props["@attributes"].get("id").is_some());
    assert!(props.get("count").is_some());
    assert_eq!(json!(0), props["count"]);
}
