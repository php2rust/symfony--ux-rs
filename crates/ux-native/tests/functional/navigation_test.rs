//! Port of `Symfony\UX\Native\Tests\Functional\NavigationTest`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native tests/Functional/NavigationTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_browser_kit::abstract_browser::{AbstractBrowser, RequestOptions};
use symfony_framework_bundle::test::WebTestCase;
use symfony_framework_bundle::test::web_test_assertions::{
    assert_response_header_same, assert_response_is_successful, assert_response_redirects,
    assert_response_status_code_same,
};
use symfony_framework_bundle::test::web_test_case::SharedClient;

use crate::navigation_kernel::{Hooks, declare_controllers, kernel_test_case};
use crate::test_kernel::one_at_a_time;

const NATIVE_USER_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 Hotwire Native iOS; Turbo Native iOS; bridge-components: [];";

fn web_test_case() -> WebTestCase<Hooks> {
    declare_controllers();
    WebTestCase::new(kernel_test_case(
        "Symfony\\UX\\Native\\Tests\\Functional\\NavigationTest",
    ))
}

fn request(client: &SharedClient, method: &str, path: &str) {
    client
        .with_mut(|browser| browser.request(method, path, RequestOptions::default()))
        .unwrap();
}

fn content(client: &SharedClient) -> String {
    client.with(|browser| {
        browser
            .get_internal_response()
            .unwrap()
            .get_content()
            .to_string_lossy()
            .into_owned()
    })
}

#[rstest]
#[case::recede("/recede_historical_location", "Going back…")]
#[case::refresh("/refresh_historical_location", "Refreshing…")]
#[case::resume("/resume_historical_location", "Staying put…")]
fn testHistoricalLocationRespondsWithoutBeingIndexed(#[case] path: &str, #[case] message: &str) {
    let _one = one_at_a_time();
    let case = web_test_case();
    let client = case
        .create_client(&PhpArray::new(), &PhpArray::new())
        .unwrap();
    request(&client, "GET", path);

    assert_response_status_code_same(200, "", None).unwrap();
    assert_response_header_same("X-Robots-Tag", "noindex", "").unwrap();
    let content = content(&client);
    assert!(content.contains(&format!("<p>{message}</p>")), "{content}");
}

#[test]
fn testNativeAppIsSentToTheHistoricalLocationAndKeepsTheFlash() {
    let _one = one_at_a_time();
    let case = web_test_case();
    let client = case
        .create_client(
            &PhpArray::new(),
            &php_array!["HTTP_USER_AGENT" => NATIVE_USER_AGENT],
        )
        .unwrap();
    request(&client, "POST", "/notes/new");

    assert_response_redirects(Some("/refresh_historical_location"), Some(303), "", None).unwrap();

    client.with_mut(AbstractBrowser::follow_redirect).unwrap();
    assert_response_is_successful("", None).unwrap();

    request(&client, "GET", "/notes");
    assert_eq!(content(&client), "Note created.");
}

#[test]
fn testBrowserIsSentToTheTargetAndKeepsTheFlash() {
    let _one = one_at_a_time();
    let case = web_test_case();
    let client = case
        .create_client(&PhpArray::new(), &PhpArray::new())
        .unwrap();
    request(&client, "POST", "/notes/new");

    assert_response_redirects(Some("/notes"), Some(303), "", None).unwrap();

    client.with_mut(AbstractBrowser::follow_redirect).unwrap();
    assert_eq!(content(&client), "Note created.");
}
