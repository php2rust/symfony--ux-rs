//! Port of tests/Request/TurboFrameRequestFunctionalTest.php.
//!
//! Upstream: symfony/ux-turbo tests/Request/TurboFrameRequestFunctionalTest.php

use php_value::json::decode_assoc;
use php_value::{PhpArray, Value, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::test::WebTestCase;

use crate::test_kernel::{kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\Turbo\\Tests\\Request\\TurboFrameRequestFunctionalTest";

/// `$client->request('GET', '/turboFrameRequest', [], [], $server)`: the
/// status code and the JSON content of the response.
fn request(server: PhpArray) -> (i64, Value) {
    let _one = one_at_a_time();
    let case = WebTestCase::new(kernel_test_case(CLASS));
    let client = case
        .create_client(&PhpArray::new(), &PhpArray::new())
        .expect("createClient()");
    let options = RequestOptions {
        server,
        ..RequestOptions::default()
    };
    client
        .with_mut(|browser| browser.request("GET", "/turboFrameRequest", options))
        .expect("GET /turboFrameRequest");
    let (status, content) = client.with(|browser| {
        let response = browser.get_internal_response().expect("response");
        (
            response.get_status_code(),
            response.get_content().to_string_lossy().into_owned(),
        )
    });
    case.tear_down().expect("tearDown()");
    (
        status,
        decode_assoc(content.as_bytes(), 512, false).expect("JSON"),
    )
}

#[test]
fn testIsNotTurboFrameRequestWithoutHeader() {
    let (status, content) = request(PhpArray::new());
    // assertResponseIsSuccessful()
    assert!((200..300).contains(&status));
    assert_eq!(
        Value::Array(php_array![
            "turbo_is_frame_request" => false,
            "turbo_frame_request_id" => Value::Null,
        ]),
        content
    );
}

#[test]
fn testIsTurboFrameRequestWithHeader() {
    let (status, content) = request(php_array!["HTTP_Turbo-Frame" => "my_frame"]);
    assert!((200..300).contains(&status));
    assert_eq!(
        Value::Array(php_array![
            "turbo_is_frame_request" => true,
            "turbo_frame_request_id" => "my_frame",
        ]),
        content
    );
}
