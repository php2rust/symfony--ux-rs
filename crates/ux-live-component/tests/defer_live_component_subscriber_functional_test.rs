//! tests/Functional/EventListener/DeferLiveComponentSubscriberTest.php:
//! deferred and lazy components rendered by the test kernel's templates.
//!
//! Upstream: symfony/ux-live-component tests/Functional/EventListener/DeferLiveComponentSubscriberTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::json::{decode_assoc, encode};
use php_value::{Value, php_array};
use rstest::rstest;
use symfony_dom_crawler::Crawler;

use crate::browser::{Browser, urlencode};

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\EventListener\\DeferLiveComponentSubscriberTest";

/// `->visit($url)->assertSuccessful()->crawler()`.
fn visit(browser: &Browser, url: &str) -> Crawler {
    browser.visit(url).assert_successful().crawler()
}

/// `$crawler->filter($selector)`.
fn filter(crawler: &Crawler, selector: &str) -> Crawler {
    crawler.filter(selector).expect("filter")
}

/// `$crawler->html()`.
fn html(crawler: &Crawler) -> String {
    crawler.html(None).expect("html")
}

/// `$crawler->attr($name)`.
fn attr(crawler: &Crawler, name: &str) -> Option<String> {
    crawler.attr(name, None).expect("attr")
}

/// Mounts `deferred_component` with the id of the placeholder `div`, then
/// renders it through `/_components/deferred_component?props=...`: its
/// `div`.
fn render_deferred(browser: &Browser, div: &Crawler) -> Crawler {
    let id = attr(div, "id").expect("id");
    let component = browser.mount_component("deferred_component", php_array! { "id" => id });
    let props = browser.dehydrate_component(&component);
    let json = encode(&Value::Array(props), 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .expect("json_encode");
    filter(
        &visit(
            browser,
            &format!("/_components/deferred_component?props={}", urlencode(&json)),
        ),
        "div",
    )
}

#[test]
fn testItSetsDeferredTemplateIfLiveIdNotPassed() {
    let browser = Browser::new(CLASS);
    let div = filter(
        &visit(&browser, "/render-template/render_deferred_component"),
        "div",
    );

    assert_eq!("", html(&div).trim());
    assert_eq!(
        Some("live:connect->live#$render".to_owned()),
        attr(&div, "data-action")
    );

    let div = render_deferred(&browser, &div);

    assert_eq!("Long awaited data", html(&div));
}

#[test]
fn testItIncludesGivenTemplateWhileLoadingDeferredComponent() {
    let browser = Browser::new(CLASS);
    let div = filter(
        &visit(
            &browser,
            "/render-template/render_deferred_component_with_template",
        ),
        "div",
    );

    assert_eq!(
        "I'm loading a reaaaally slow live component",
        html(&div).trim()
    );

    let div = render_deferred(&browser, &div);

    assert!(html(&div).contains("Long awaited data"));
}

#[test]
fn testItIncludesComponentTemplateBlockAsPlaceholder() {
    let browser = Browser::new(CLASS);
    let div = filter(
        &visit(
            &browser,
            "/render-template/render_deferred_component_with_placeholder",
        ),
        "div",
    );

    assert_eq!(
        "<span class=\"loading-row\"></span><span class=\"loading-row\"></span>",
        html(&div).trim()
    );
}

#[test]
fn testItDoesNotIncludesPlaceholderWhenRendered() {
    let browser = Browser::new(CLASS);
    let div = visit(
        &browser,
        "/render-template/render_component_with_placeholder",
    );

    assert!(!html(&div).contains("<span class=\"loading-row\">"));
}

#[test]
fn testItAllowsToSetCustomLoadingHtmlTag() {
    let browser = Browser::new(CLASS);
    let crawler = visit(
        &browser,
        "/render-template/render_deferred_component_with_li_tag",
    );

    assert_eq!(0, filter(&crawler, "div").count());
    assert_eq!(1, filter(&crawler, "li").count());
}

#[test]
fn testLazyComponentIsNotRendered() {
    let browser = Browser::new(CLASS);
    let crawler = visit(&browser, "/render-template/render_lazy_component");

    let div = filter(&crawler, "div");

    assert_eq!("", html(&div).trim());
    assert_eq!(Some("lazy".to_owned()), attr(&div, "loading"));
    assert_eq!(
        Some("live:appear->live#$render".to_owned()),
        attr(&div, "data-action")
    );
}

/// `provideLoadingValues()`: `'?loading='.false` is `?loading=`.
#[rstest]
#[case::lazy("lazy", false)]
#[case::false_value("", true)]
#[case::empty("", true)]
fn testLazyComponentRenderingDependsOnLazyValue(#[case] lazy: &str, #[case] is_rendered: bool) {
    let browser = Browser::new(CLASS);
    browser
        .visit(&format!(
            "/render-template/render_lazy_component_with_value?loading={lazy}"
        ))
        .assert_successful();

    browser.assert_element_count("#count", usize::from(is_rendered));
    browser.assert_element_count("[loading=\"lazy\"]", usize::from(!is_rendered));
}

#[test]
fn testLazyComponentIsRenderedLaterWithInitialData() {
    let browser = Browser::new(CLASS);
    let crawler = visit(&browser, "/render-template/render_lazy_component");

    let component_div = filter(&crawler, "div");
    assert_eq!("", html(&component_div).trim());

    let props = attr(&component_div, "data-live-props-value").expect("props");
    let Ok(Value::Array(props)) = decode_assoc(props.as_bytes(), 512, false) else {
        panic!("props {props:?}");
    };

    browser
        .throw_exceptions()
        .post_props("/_components/tally_component", &props)
        .assert_successful();

    assert_eq!(1, filter(&browser.crawler(), "#count").count());
    browser.assert_element_attribute_contains("#count", "value", "7");
}

#[test]
fn testSubscriberDoesNotHandleTwigComponent() {
    let browser = Browser::new(CLASS);
    let crawler = visit(&browser, "/render-template/render_lazy_twig_component");

    assert_eq!(1, filter(&crawler, "[loading=\"lazy\"]").count());
    assert_eq!(0, filter(&crawler, "[data-controller]").count());

    let component_div = filter(&crawler, "div");
    assert_eq!(
        "<div loading=\"lazy\">FooBar</div>",
        component_div.outer_html().expect("outerHtml").trim()
    );
}
