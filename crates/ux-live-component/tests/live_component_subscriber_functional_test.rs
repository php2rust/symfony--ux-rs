//! tests/Functional/EventListener/LiveComponentSubscriberTest.php: live
//! component requests to the test kernel: renders, actions, hooks and
//! embedded templates. The tests whose components use Doctrine entities
//! (`testCanRenderComponentAsHtml`, `testWithNullableEntity`), Security
//! (`testCanHaveControllerAttributes`,
//! `testCanInjectSecurityUserIntoAction`) stay pending: the reduced test
//! kernel has neither.
//!
//! Upstream: symfony/ux-live-component tests/Functional/EventListener/LiveComponentSubscriberTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::{PhpArray, Value};

use crate::browser::Browser;

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Functional\\EventListener\\LiveComponentSubscriberTest";

/// The deterministic id of the "component2" component in
/// `render_embedded_with_blocks.html.twig`. If that template changes, this
/// will need to be updated.
const DETERMINISTIC_ID: i64 = 21_098_427_781;

/// The deterministic id of the "component2" component in
/// `render_multiple_embedded_with_blocks.html.twig`.
const DETERMINISTIC_ID_MULTI_2: i64 = 30_904_230_242;

/// `$this->dehydrateComponent($this->mountComponent($name, $data))
/// ->getProps()`.
fn dehydrated(browser: &Browser, name: &str, data: PhpArray) -> PhpArray {
    browser.dehydrate_component(&browser.mount_component(name, data))
}

/// `['data-host-template' => $obscuredName, 'data-embedded-template-index'
/// => $index]`.
fn embedded(obscured_name: &str, index: i64) -> PhpArray {
    let mut data = PhpArray::new();
    data.insert("data-host-template", Value::from(obscured_name));
    data.insert("data-embedded-template-index", Value::Int(index));
    data
}

#[test]
fn testCanRenderComponentAsHtmlWithAlternateRoute() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "alternate_route", PhpArray::new());

    browser
        .throw_exceptions()
        .post_props("/alt/alternate_route", &props)
        .assert_successful()
        .assert_on("/alt/alternate_route")
        .assert_contains("From alternate route. (count: 0)");
}

#[test]
fn testCanExecuteComponentActionNormalRoute() {
    let browser = Browser::new(CLASS);
    let obscured_name = "4bd9245af4594aa28cb77583c29e188e";
    browser.add_template_map(obscured_name, "render_embedded_with_blocks.html.twig");
    let props = dehydrated(
        &browser,
        "component2",
        embedded(obscured_name, DETERMINISTIC_ID),
    );

    browser
        .throw_exceptions()
        .post_props("/_components/component2", &props)
        .assert_successful()
        .assert_header_contains("Content-Type", "html")
        .assert_contains("Count: 1")
        .post_props("/_components/component2/increase", &props)
        .assert_successful()
        .assert_header_contains("Content-Type", "html")
        .assert_contains("Count: 2")
        .assert_see("Embedded content with access to context, like count=2");
}

#[test]
fn testCanExecuteComponentActionWithAlternateRoute() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "alternate_route", PhpArray::new());

    browser
        .throw_exceptions()
        .post_props("/alt/alternate_route", &props)
        .assert_successful()
        .assert_contains("count: 0")
        .post_props("/alt/alternate_route/increase", &props)
        .assert_successful()
        .assert_on("/alt/alternate_route/increase")
        .assert_contains("count: 1");
}

#[test]
fn testCannotExecuteComponentActionForGetRequest() {
    Browser::new(CLASS)
        .visit("/_components/component2/increase")
        .assert_status(405);
}

#[test]
fn testCannotExecuteComponentDefaultActionForGetRequestWhenMethodIsPost() {
    Browser::new(CLASS)
        .visit("/_components/with_method_post/__invoke")
        .assert_status(405);
}

#[test]
fn testPreReRenderHookOnlyExecutedDuringAjax() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "component2", PhpArray::new());

    browser
        .visit("/render-template/render_component2")
        .assert_successful()
        .assert_see("PreReRenderCalled: No")
        .post_props("/_components/component2", &props)
        .assert_successful()
        .assert_see("PreReRenderCalled: Yes");
}

#[test]
fn testItAddsEmbeddedTemplateContextToEmbeddedComponents() {
    let browser = Browser::new(CLASS);
    let obscured_name = "1918f197faab43278ba06c0a672a2b97";
    browser.add_template_map(obscured_name, "render_embedded_with_blocks.html.twig");
    let props = dehydrated(
        &browser,
        "component2",
        embedded(obscured_name, DETERMINISTIC_ID),
    );

    browser
        .visit("/render-template/render_embedded_with_blocks")
        .assert_successful()
        .assert_see("PreReRenderCalled: No")
        .assert_see("Embedded content with access to context, like count=1")
        .assert_see_element(".component2")
        .assert_element_attribute_contains(
            ".component2",
            "data-live-props-value",
            &format!("\"data-host-template\":\"{obscured_name}\""),
        )
        .assert_element_attribute_contains(
            ".component2",
            "data-live-props-value",
            &format!("\"data-embedded-template-index\":{DETERMINISTIC_ID}"),
        )
        .post_props("/_components/component2", &props)
        .assert_successful()
        .assert_see("PreReRenderCalled: Yes")
        .assert_see("Embedded content with access to context, like count=1");
}

#[test]
fn testItWorksWithNamespacedTemplateNamesForEmbeddedComponents() {
    let browser = Browser::new(CLASS);
    let obscured_name = "fb7992f74bbb43c08e47b7cf5c880edb";
    browser.add_template_map(obscured_name, "render_embedded_with_blocks.html.twig");

    browser
        .visit("/render-namespaced-template/render_embedded_with_blocks")
        .assert_successful()
        .assert_element_attribute_contains(
            ".component2",
            "data-live-props-value",
            &format!("\"data-host-template\":\"{obscured_name}\""),
        );
}

/// `testItUseBlocksFromEmbeddedContextUsingMultipleComponents` (`url`
/// renders the template) and its namespaced-template variant.
fn multiple_embedded_components(url: &str) {
    let browser = Browser::new(CLASS);
    let obscured_name = "5c474b02358c46cca3da7340cc79cc2e";
    browser.add_template_map(
        obscured_name,
        "render_multiple_embedded_with_blocks.html.twig",
    );
    let props = dehydrated(
        &browser,
        "component2",
        embedded(obscured_name, DETERMINISTIC_ID_MULTI_2),
    );

    browser
        .visit(url)
        .assert_successful()
        .assert_see_in("#component1", "Overridden content from component 1")
        .assert_see_in(
            "#component2",
            "Overridden content from component 2 on same line - count: 1",
        )
        .assert_see_in("#component3", "PreReRenderCalled: No")
        .post_props("/_components/component2/increase", &props)
        .assert_successful()
        .assert_header_contains("Content-Type", "html")
        .assert_see("Overridden content from component 2 on same line - count: 2");
}

#[test]
fn testItUseBlocksFromEmbeddedContextUsingMultipleComponents() {
    multiple_embedded_components("/render-template/render_multiple_embedded_with_blocks");
}

#[test]
fn testItUseBlocksFromEmbeddedContextUsingMultipleComponentsWithNamespacedTemplate() {
    multiple_embedded_components(
        "/render-namespaced-template/render_multiple_embedded_with_blocks",
    );
}

#[test]
fn testInjectsLiveArgs() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "component6", PhpArray::new());
    let mut arguments = PhpArray::new();
    arguments.insert("arg1", Value::from("hello"));
    arguments.insert("arg2", Value::Int(666));
    arguments.insert("custom", Value::from("33.3"));

    browser
        .throw_exceptions()
        .post_props("/_components/component6", &props)
        .assert_successful()
        .assert_header_contains("Content-Type", "html")
        .assert_contains("Arg1: not provided")
        .assert_contains("Arg2: not provided")
        .assert_contains("Arg3: not provided")
        .post_data("/_components/component6/inject", &props, Some(&arguments))
        .assert_successful()
        .assert_header_contains("Content-Type", "html")
        .assert_contains("Arg1: hello")
        .assert_contains("Arg2: 666")
        .assert_contains("Arg3: 33.3");
}
