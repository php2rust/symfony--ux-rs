//! Port of tests/Request/RequestListenerTest.php.
//!
//! Upstream: symfony/ux-turbo tests/Request/RequestListenerTest.php

use php_value::json::decode_assoc;
use php_value::{PhpArray, Value, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_framework_bundle::test::WebTestCase;
use symfony_framework_bundle::test::web_test_case::SharedClient;
use symfony_ux_turbo::turbo_bundle::STREAM_FORMAT;

use crate::test_kernel::{kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\Turbo\\Tests\\Request\\RequestListenerTest";

/// `$this->assertPreferredFormat()`.
fn assert_preferred_format(client: &SharedClient) {
    client
        .with_mut(|browser| browser.request("POST", "/turboRequest", RequestOptions::default()))
        .expect("POST /turboRequest");
    let response = client.with(|browser| {
        browser
            .get_internal_response()
            .expect("response")
            .get_content()
            .to_string_lossy()
            .into_owned()
    });
    // assertJsonStringEqualsJsonString()
    assert_eq!(
        Value::Array(php_array!["preferred_format" => STREAM_FORMAT]),
        decode_assoc(response.as_bytes(), 512, false).expect("JSON")
    );
}

#[test]
fn testAddsTurboRequestFormat() {
    let _one = one_at_a_time();
    let case = WebTestCase::new(kernel_test_case(CLASS));
    let client = case
        .create_client(
            &PhpArray::new(),
            &php_array![
                "HTTP_ACCEPT" => "text/vnd.turbo-stream.html, text/html, application/xhtml+xml",
            ],
        )
        .expect("createClient()");
    // simulate worker mode
    client.with_mut(KernelBrowserMethods::disable_reboot);

    // request twice to test if listener is always called
    assert_preferred_format(&client);
    assert_preferred_format(&client);
    case.tear_down().expect("tearDown()");
}
