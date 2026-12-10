//! The part of zenstruck/browser's `HasBrowser` the functional tests use
//! (`browser()->visit()`, `assertSuccessful()`, `assertContains()`,
//! `crawler()`): a `KernelBrowser` over the booted
//! test kernel (`WebTestCase::createClient()`), with the test kernel's
//! controllers declared on the thread. zenstruck/browser is not ported.
//!
//! Upstream: none

use std::sync::MutexGuard;

use php_value::PhpArray;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dom_crawler::Crawler;
use symfony_framework_bundle::test::WebTestCase;
use symfony_framework_bundle::test::web_test_case::SharedClient;

use crate::kernel_controllers;
use crate::test_kernel::{Hooks, add_template_map, kernel_test_case, one_at_a_time};

/// `$this->browser()`: one client of one booted kernel. Dropping it is
/// the test's `tearDown()`.
pub struct Browser {
    case: WebTestCase<Hooks>,
    client: SharedClient,
    _one: MutexGuard<'static, ()>,
}

impl Browser {
    /// `$this->browser()` in the test class `class`.
    pub fn new(class: &'static str) -> Self {
        let one = one_at_a_time();
        kernel_controllers::declare();
        let case = WebTestCase::new(kernel_test_case(class));
        let client = case
            .create_client(&PhpArray::new(), &PhpArray::new())
            .expect("client");
        Self {
            case,
            client,
            _one: one,
        }
    }

    /// `$this->addTemplateMap($obscuredName, $templateName)`.
    pub fn add_template_map(&self, obscured_name: &str, template_name: &str) -> &Self {
        self.case
            .with_test_container(|container| {
                add_template_map(container, obscured_name, template_name)
            })
            .expect("template map");
        self
    }

    /// `->request($method, $url, $options)`.
    pub fn request(&self, method: &str, url: &str, options: RequestOptions) -> &Self {
        self.client
            .with_mut(|browser| browser.request(method, url, options))
            .unwrap_or_else(|e| panic!("{method} {url}: {e:?}"));
        self
    }

    /// `->visit($url)`, `->get($url)`.
    pub fn visit(&self, url: &str) -> &Self {
        self.request("GET", url, RequestOptions::default())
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

    /// `->assertSuccessful()`: a 2xx status.
    pub fn assert_successful(&self) -> &Self {
        let status = self.status();
        assert!(
            (200..300).contains(&status),
            "Expected successful status code (2xx), got {status}:\n{}",
            self.content()
        );
        self
    }

    /// `->crawler()`.
    pub fn crawler(&self) -> Crawler {
        self.client
            .with(|browser| browser.get_crawler().expect("crawler").clone())
    }

    /// `->assertContains($text)`.
    pub fn assert_contains(&self, text: &str) -> &Self {
        self.assert_see(text)
    }

    /// `->assertSee($text)`.
    pub fn assert_see(&self, text: &str) -> &Self {
        let content = self.content();
        assert!(
            content.contains(text),
            "Expected to see {text:?}:\n{content}"
        );
        self
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.case.tear_down();
    }
}
