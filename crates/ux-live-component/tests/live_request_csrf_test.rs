//! tests/Functional/Form/LiveRequestCsrfTest.php: live requests of a
//! form component with stateless and with stateful CSRF tokens.
//!
//! Upstream: symfony/ux-live-component tests/Functional/Form/LiveRequestCsrfTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::{PhpArray, Value, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_browser_kit::cookie::Cookie;

use crate::browser::Browser;

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\Form\\LiveRequestCsrfTest";
const CSRF_ERROR: &str = "The CSRF token is invalid.";
const COMPONENT: &str = "/_components/form_with_collection_type";

/// `$client->getCrawler()->filter('input[name="blog_post_form[_token]"]')->attr('value')`.
fn token(browser: &Browser) -> Option<String> {
    browser
        .crawler()
        .filter("input[name=\"blog_post_form[_token]\"]")
        .expect("filter")
        .attr("value", None)
        .expect("attr")
}

/// `$client->request('POST', '/submit-csrf-form', ...)`.
fn submit_csrf_form(browser: &Browser, token: &str) {
    browser.request(
        "POST",
        "/submit-csrf-form",
        RequestOptions {
            parameters: php_array! { "form" => php_array! { "_token" => token } },
            server: php_array! { "HTTP_SEC_FETCH_SITE" => "same-origin" },
            ..RequestOptions::default()
        },
    );
}

fn create_client_after_double_submit() -> Browser {
    let browser = Browser::with_environment(CLASS, "stateless_csrf");
    browser.visit("/render-template/render_form_with_collection_type");
    assert_eq!(Some("csrf-token"), self::token(&browser).as_deref());

    // base64_encode(random_bytes(18))
    let token = "q83vASNFZ4mrze8BI0VniavN";
    let name = format!("csrf-token_{token}");
    browser.with_cookie_jar(|jar| jar.set(Cookie::new(&name, Some("csrf-token"))));
    submit_csrf_form(&browser, token);
    browser.assert_successful();
    browser.with_cookie_jar(|jar| jar.expire(&name, None, None));
    browser
}

/// `requestLive($client, $url, $updated)`.
fn request_live(browser: &Browser, url: &str, updated: PhpArray) {
    browser.visit("/render-template/render_form_with_collection_type");
    let props = browser.live_props("[data-controller=\"live\"]");

    browser.post_json(
        url,
        &php_array! { "props" => props, "updated" => updated, "args" => PhpArray::new() },
        php_array! {
            "HTTP_ACCEPT" => "application/vnd.live-component+html",
            "HTTP_X_REQUESTED_WITH" => "XMLHttpRequest",
            "HTTP_SEC_FETCH_SITE" => "same-origin",
        },
    );
}

fn is_validated() -> PhpArray {
    php_array! { "isValidated" => true }
}

#[test]
fn testReRenderAfterDoubleSubmitDoesNotFailCsrf() {
    let browser = create_client_after_double_submit();

    request_live(&browser, COMPONENT, is_validated());

    browser
        .assert_status(422)
        .assert_contains("name=\"blog_post_form[_token]\"")
        .assert_contains("The title field should not be blank")
        .assert_not_contains(CSRF_ERROR);
}

#[test]
fn testReRenderStillRendersTheStatelessToken() {
    let browser = create_client_after_double_submit();

    request_live(&browser, COMPONENT, is_validated());

    assert_eq!(Some("csrf-token"), token(&browser).as_deref());
}

#[test]
fn testLiveActionAfterDoubleSubmitDoesNotFailCsrf() {
    let browser = create_client_after_double_submit();

    request_live(
        &browser,
        "/_components/form_with_collection_type/save",
        php_array! {
            "blog_post_form.title" => "Title",
            "blog_post_form.content" => "Content ".repeat(20),
            "blog_post_form.comments.0.content" => "Comment",
        },
    );

    browser.assert_successful().assert_not_contains(CSRF_ERROR);
}

#[test]
fn testRegularSubmitStillValidatesCsrf() {
    let browser = Browser::with_environment(CLASS, "stateless_csrf");
    submit_csrf_form(&browser, "invalid");

    browser.assert_status(422);
}

#[test]
fn testLiveRequestStillRejectsAnInvalidSessionToken() {
    let browser = Browser::with_environment(CLASS, "stateful_csrf");

    request_live(
        &browser,
        COMPONENT,
        php_array! {
            "isValidated" => true,
            "blog_post_form._token" => Value::from("invalid"),
        },
    );

    browser.assert_contains(CSRF_ERROR);
}

#[test]
fn testLiveRequestAcceptsAValidSessionToken() {
    let browser = Browser::with_environment(CLASS, "stateful_csrf");

    request_live(&browser, COMPONENT, is_validated());

    let token = token(&browser);
    assert!(token.is_some() && token.as_deref() != Some("csrf-token"));
    browser.assert_not_contains(CSRF_ERROR);
}
