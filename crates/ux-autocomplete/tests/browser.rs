//! The part of zenstruck/browser's `HasBrowser` the functional tests use
//! (`get()`, `post()`, `actingAs()`, `assertJsonMatches()`,
//! `assertElement*()`): a `KernelBrowser` over the booted test kernel,
//! with the test kernel's controllers declared on the thread.
//! zenstruck/browser is not ported.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the web test case is shared as Rc, as PHPUnit shares the test case"
)]

use std::rc::Rc;
use std::sync::MutexGuard;

use php_value::{PhpArray, Value};
use serde_json::Value as Json;
use symfony_browser_kit::Error;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dom_crawler::Crawler;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_framework_bundle::test::WebTestCase;
use symfony_framework_bundle::test::web_test_case::SharedClient;
use symfony_security_core::user::user_interface::UserRef;

use crate::foundry::FoundryTest;
use crate::integration::test_service;
use crate::kernel_controllers;
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

/// `$this->browser()`: one client of one booted kernel. Dropping it is
/// the test's `tearDown()`.
pub struct Browser {
    /// `Factories` and `ResetDatabase`: Foundry shuts down before the
    /// kernel (`#[After]`, then `tearDown()`).
    foundry: Option<FoundryTest>,
    case: Rc<WebTestCase<Hooks>>,
    client: SharedClient,
    _one: MutexGuard<'static, ()>,
}

impl Browser {
    /// The browser of a test of the test class `class` (`use Factories;
    /// use HasBrowser; use ResetDatabase;`).
    pub fn new(class: &'static str) -> Self {
        let one = one_at_a_time();
        kernel_controllers::declare();
        let case = Rc::new(WebTestCase::new(kernel_test_case(class)));
        let foundry = Some(FoundryTest::web(class, &case));
        let client = case
            .create_client(&PhpArray::new(), &PhpArray::new())
            .expect("client");
        Self {
            foundry,
            case,
            client,
            _one: one,
        }
    }

    /// `->actingAs($user)` (zenstruck/browser: `loginUser($user, 'main')`).
    pub fn acting_as(&self, user: UserRef) -> &Self {
        self.client
            .with_mut(|browser| browser.login_user(user, "main", PhpArray::new()))
            .expect("loginUser()");
        self
    }

    /// `->request($method, $url, $options)`.
    pub fn request(&self, method: &str, url: &str, options: RequestOptions) -> &Self {
        self.client
            .with_mut(|browser| browser.request(method, url, options))
            .unwrap_or_else(|e| panic!("{method} {url}: {e:?}"));
        self
    }

    /// `->get($url)`.
    pub fn get(&self, url: &str) -> &Self {
        self.request("GET", url, RequestOptions::default())
    }

    /// The exception `->get($url)` throws.
    pub fn get_error(&self, url: &str) -> Error {
        self.client
            .with_mut(|browser| browser.request("GET", url, RequestOptions::default()))
            .err()
            .unwrap_or_else(|| panic!("GET {url}: no exception"))
    }

    /// `->get($url, ['server' => $server])`.
    pub fn get_with_server(&self, url: &str, server: PhpArray) -> &Self {
        self.request(
            "GET",
            url,
            RequestOptions {
                server,
                ..RequestOptions::default()
            },
        )
    }

    /// `->post($url, ['body' => $body])`.
    pub fn post(&self, url: &str, body: PhpArray) -> &Self {
        self.request(
            "POST",
            url,
            RequestOptions {
                parameters: body,
                ..RequestOptions::default()
            },
        )
    }

    /// A new `$this->browser()`, which does not throw the exceptions.
    pub fn catch_exceptions(&self) -> &Self {
        self.client
            .with_mut(|browser| browser.catch_exceptions(true));
        self
    }

    /// `self::getContainer()->get($id)`.
    pub fn service(&self, id: &str) -> Value {
        test_service(&self.case, id)
    }

    /// `crawler()->filter($selector)->attr($attribute)`.
    pub fn element_attribute(&self, selector: &str, attribute: &str) -> String {
        self.elements(selector)
            .attr(attribute, None)
            .expect("attr()")
            .unwrap_or_else(|| panic!("no {attribute}"))
    }

    /// `->throwExceptions()`.
    pub fn throw_exceptions(&self) -> &Self {
        self.client
            .with_mut(|browser| browser.catch_exceptions(false));
        self
    }

    /// The status code of the last response.
    pub fn status(&self) -> i64 {
        self.client.with(|browser| {
            browser
                .get_internal_response()
                .expect("response")
                .get_status_code()
        })
    }

    /// The content of the last response.
    pub fn content(&self) -> String {
        self.client.with(|browser| {
            browser
                .get_internal_response()
                .expect("response")
                .get_content()
                .to_string_lossy()
                .into_owned()
        })
    }

    /// `json()->decoded()`.
    pub fn json(&self) -> Json {
        let content = self.content();
        serde_json::from_str(&content).unwrap_or_else(|e| panic!("not JSON: {e}\n{content}"))
    }

    /// `->assertStatus($expected)`.
    #[track_caller]
    pub fn assert_status(&self, expected: i64) -> &Self {
        assert_eq!(expected, self.status(), "{}", self.content());
        self
    }

    /// `->assertSuccessful()`: a 2xx status.
    #[track_caller]
    pub fn assert_successful(&self) -> &Self {
        let status = self.status();
        assert!(
            (200..300).contains(&status),
            "Expected successful status code (2xx), got {status}:\n{}",
            self.content()
        );
        self
    }

    /// `->assertJsonMatches($expression, $expected)`: the `JMESPath`
    /// `expression` on the decoded content is the same as `expected`.
    #[track_caller]
    pub fn assert_json_matches(&self, expression: &str, expected: impl Into<Json>) -> &Self {
        let content = self.content();
        let data = jmespath::Variable::from_json(&content)
            .unwrap_or_else(|e| panic!("not JSON: {e}\n{content}"));
        let actual = jmespath::compile(expression)
            .unwrap_or_else(|e| panic!("{expression}: {e}"))
            .search(data)
            .unwrap_or_else(|e| panic!("{expression}: {e}\n{content}"));
        let actual = serde_json::to_value(&*actual).expect("a JSON value");
        assert_eq!(expected.into(), actual, "{expression} in {content}");
        self
    }

    /// The elements `selector` selects in the last response.
    fn elements(&self, selector: &str) -> Crawler {
        self.client
            .with(|browser| browser.get_crawler().expect("crawler").clone())
            .filter(selector)
            .expect("filter")
    }

    /// `->assertElementAttributeContains($selector, $attribute, $expected)`.
    #[track_caller]
    pub fn assert_element_attribute_contains(
        &self,
        selector: &str,
        attribute: &str,
        expected: &str,
    ) -> &Self {
        let value = self
            .elements(selector)
            .attr(attribute, None)
            .expect("attr")
            .unwrap_or_else(|| panic!("no {attribute} on {selector:?}:\n{}", self.content()));
        assert!(
            value.contains(expected),
            "Expected {selector:?}[{attribute}] ({value:?}) to contain {expected:?}"
        );
        self
    }

    /// `->assertElementCount($selector, $count)`.
    #[track_caller]
    pub fn assert_element_count(&self, selector: &str, count: usize) -> &Self {
        assert_eq!(
            count,
            self.elements(selector).count(),
            "elements matching {selector:?}:\n{}",
            self.content()
        );
        self
    }

    /// `->assertContains($text)`.
    #[track_caller]
    pub fn assert_contains(&self, text: &str) -> &Self {
        let content = self.content();
        assert!(
            content.contains(text),
            "Expected to find {text:?}:\n{content}"
        );
        self
    }

    /// `->assertNotContains($text)`.
    #[track_caller]
    pub fn assert_not_contains(&self, text: &str) -> &Self {
        let content = self.content();
        assert!(
            !content.contains(text),
            "Expected not to find {text:?}:\n{content}"
        );
        self
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.foundry.take();
        let _ = self.case.tear_down();
    }
}
