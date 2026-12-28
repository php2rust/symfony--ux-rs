//! The part of zenstruck/browser's `HasBrowser` the functional tests use
//! (`browser()->visit()`, `assertSuccessful()`, `assertContains()`,
//! `crawler()`): a `KernelBrowser` over the booted
//! test kernel (`WebTestCase::createClient()`), with the test kernel's
//! controllers declared on the thread. zenstruck/browser is not ported.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the web test case is shared as Rc, as PHPUnit shares the test case"
)]

use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::MutexGuard;

use php_value::json::{decode_assoc, encode};
use php_value::{Key, Object, PhpArray, Value, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_browser_kit::cookie_jar::CookieJar;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dom_crawler::Crawler;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_framework_bundle::test::WebTestCase;
use symfony_framework_bundle::test::web_test_case::SharedClient;
use symfony_security_core::authentication::token::storage::token_storage::token_storage_of;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::UserRef;
use symfony_ux_live_component::dependency_injection::service_objects::{
    hydrator_of, metadata_factory_of,
};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::dependency_injection::service_objects::component_factory_of;
use symfony_ux_twig_component::mounted_component::MountedComponentHandle;

use crate::foundry::FoundryTest;
use crate::kernel_controllers;
use crate::test_kernel::{Hooks, add_template_map, kernel_test_case, one_at_a_time};

/// The live id `mountComponent()` gives a component without one.
const DUMMY_LIVE_ID: &str = "in-a-real-scenario-it-would-already-have-one";
const COMPONENT_FACTORY: &str = "ux.twig_component.component_factory";
const METADATA_FACTORY: &str = "ux.live_component.metadata_factory";
const HYDRATOR: &str = "ux.live_component.component_hydrator";

/// `json_encode($data)`.
fn json(data: &PhpArray) -> String {
    encode(&Value::Array(data.clone()), 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .expect("json_encode")
}

/// `urlencode($string)`.
pub fn urlencode(string: &str) -> String {
    let mut encoded = String::new();
    for byte in string.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                encoded.push(char::from(byte));
            }
            b' ' => encoded.push('+'),
            _ => {
                let _ = write!(encoded, "%{byte:02X}");
            }
        }
    }
    encoded
}

/// `http_build_query($data)` for string values.
pub fn http_build_query(data: &[(&str, String)]) -> String {
    data.iter()
        .map(|(key, value)| format!("{}={}", urlencode(key), urlencode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// `json_encode($data)` of an array.
pub fn json_encode(data: &PhpArray) -> String {
    json(data)
}

/// `$this->browser()`: one client of one booted kernel. Dropping it is
/// the test's `tearDown()`.
pub struct Browser {
    /// `Factories` and `ResetDatabase`, for a test class that uses them:
    /// Foundry shuts down before the kernel (`#[After]`, then
    /// `tearDown()`).
    foundry: Option<FoundryTest>,
    case: Rc<WebTestCase<Hooks>>,
    client: SharedClient,
    _one: MutexGuard<'static, ()>,
}

impl Browser {
    /// `$this->browser()` in the test class `class`.
    pub fn new(class: &'static str) -> Self {
        Self::create(class, false)
    }

    /// `$this->browser()` in the test class `class`, which uses
    /// Foundry's `Factories` and `ResetDatabase`.
    pub fn with_foundry(class: &'static str) -> Self {
        Self::create(class, true)
    }

    /// `createClient(['environment' => $environment])`.
    pub fn with_environment(class: &'static str, environment: &str) -> Self {
        Self::start(class, false, &php_array! { "environment" => environment })
    }

    fn create(class: &'static str, foundry: bool) -> Self {
        Self::start(class, foundry, &PhpArray::new())
    }

    fn start(class: &'static str, foundry: bool, options: &PhpArray) -> Self {
        let one = one_at_a_time();
        kernel_controllers::declare();
        let case = Rc::new(WebTestCase::new(kernel_test_case(class)));
        let foundry = foundry.then(|| FoundryTest::new(class, &case));
        let client = case
            .create_client(options, &PhpArray::new())
            .expect("client");
        Self {
            foundry,
            case,
            client,
            _one: one,
        }
    }

    /// `$this->browser()` after the test used the kernel (to persist and
    /// mount): a `KernelTestCase` reboots the kernel (`static::bootKernel()`)
    /// before it makes the browser's client.
    pub fn reboot(&mut self) {
        self.case
            .ensure_kernel_shutdown()
            .expect("ensureKernelShutdown()");
        self.client = self
            .case
            .create_client(&PhpArray::new(), &PhpArray::new())
            .expect("client");
    }

    /// `->actingAs($user)` (zenstruck/browser: `loginUser($user, 'main')`).
    pub fn acting_as(&self, user: UserRef) -> &Self {
        self.client
            .with_mut(|browser| browser.login_user(user, "main", PhpArray::new()))
            .expect("loginUser()");
        self
    }

    /// `->assertAuthenticated($as)` (zenstruck/browser): the token of
    /// `security.untracked_token_storage` is the user `as`'s.
    pub fn assert_authenticated(&self, as_user: &str) -> &Self {
        let storage = self.service("security.untracked_token_storage");
        let token = token_storage_of(&storage)
            .expect("a token storage")
            .get_token()
            .expect("getToken()")
            .expect("Expected to be authenticated but NOT.");
        assert_eq!(
            as_user,
            token.get_user_identifier(),
            "Expected to be authenticated as \"{as_user}\" but authenticated as \"{}\".",
            token.get_user_identifier()
        );
        self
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

    /// A service of the booted kernel's container (`self::getContainer()
    /// ->get($id)`).
    pub fn service(&self, id: &str) -> Value {
        self.case
            .with_test_container(|container| container.get(id, InvalidBehavior::Exception))
            .expect("service")
            .unwrap_or_else(|| panic!("no {id} service"))
    }

    /// `$this->mountComponent($name, $data)`: with the dummy live id.
    pub fn mount_component(&self, name: &str, data: PhpArray) -> MountedComponentHandle {
        let mut data = data;
        let mut attributes = match data.get(&Key::from("attributes")) {
            Some(Value::Array(attributes)) => attributes.clone(),
            _ => PhpArray::new(),
        };
        if !attributes
            .get(&Key::from("id"))
            .is_some_and(Value::is_truthy)
        {
            attributes.insert("id", Value::from(DUMMY_LIVE_ID));
            data.insert("attributes", Value::Array(attributes));
        }
        self.mount_component_without_live_id(name, data)
    }

    /// `$this->mountComponent($name, $data, false)`.
    pub fn mount_component_without_live_id(
        &self,
        name: &str,
        data: PhpArray,
    ) -> MountedComponentHandle {
        component_factory_of(&self.service(COMPONENT_FACTORY))
            .expect("component factory")
            .create(name.as_bytes(), data)
            .unwrap_or_else(|e| panic!("mount {name}: {e:?}"))
    }

    /// `$this->getComponent($name)`.
    pub fn get_component(&self, name: &str) -> Object {
        component_factory_of(&self.service(COMPONENT_FACTORY))
            .expect("component factory")
            .get(name.as_bytes())
            .unwrap_or_else(|e| panic!("get {name}: {e:?}"))
    }

    /// `$this->hydrateComponent($component, $name, $props)`.
    pub fn hydrate_component(
        &self,
        component: &Object,
        name: &str,
        props: PhpArray,
    ) -> ComponentAttributes {
        let metadata = metadata_factory_of(&self.service(METADATA_FACTORY))
            .expect("metadata factory")
            .get_metadata(name.as_bytes())
            .expect("metadata");
        hydrator_of(&self.service(HYDRATOR))
            .expect("hydrator")
            .hydrate(
                component,
                props,
                &PhpArray::new(),
                &metadata,
                PhpArray::new(),
            )
            .unwrap_or_else(|e| panic!("hydrate {name}: {e:?}"))
    }

    /// `$this->dehydrateComponent($mounted)->getProps()`.
    pub fn dehydrate_component(&self, mounted: &MountedComponentHandle) -> PhpArray {
        let metadata = metadata_factory_of(&self.service(METADATA_FACTORY))
            .expect("metadata factory")
            .get_metadata(mounted.name())
            .expect("metadata");
        hydrator_of(&self.service(HYDRATOR))
            .expect("hydrator")
            .dehydrate(mounted.component(), mounted.attributes(), &metadata)
            .expect("dehydrate")
            .get_props()
            .clone()
    }

    /// `->post($url, ['body' => ['data' => json_encode(['props' =>
    /// $props])]])`.
    pub fn post_props(&self, url: &str, props: &PhpArray) -> &Self {
        self.post_data(url, props, None)
    }

    /// `->post($url, ['body' => ['data' => json_encode(['props' =>
    /// $props, 'args' => $args])]])`.
    pub fn post_data(&self, url: &str, props: &PhpArray, args: Option<&PhpArray>) -> &Self {
        self.post_with_server(url, props, args, PhpArray::new())
    }

    /// `->post($url, ['headers' => $headers, 'body' => ['data' =>
    /// json_encode(...)]])`; `server` holds the headers as `HTTP_*`
    /// server parameters.
    pub fn post_with_server(
        &self,
        url: &str,
        props: &PhpArray,
        args: Option<&PhpArray>,
        server: PhpArray,
    ) -> &Self {
        let mut data = PhpArray::new();
        data.insert("props", Value::Array(props.clone()));
        if let Some(args) = args {
            data.insert("args", Value::Array(args.clone()));
        }
        self.post_json(url, &data, server)
    }

    /// `->post($url, ['headers' => $headers, 'body' => ['data' =>
    /// json_encode($data)]])`; `server` holds the headers as `HTTP_*`
    /// server parameters.
    pub fn post_json(&self, url: &str, data: &PhpArray, server: PhpArray) -> &Self {
        let mut parameters = PhpArray::new();
        parameters.insert("data", Value::from(json(data)));
        self.request(
            "POST",
            url,
            RequestOptions {
                parameters,
                server,
                ..RequestOptions::default()
            },
        )
    }

    /// `->expectException(...)->post($url, ['body' => ['data' =>
    /// json_encode($data)]])`: what the request throws.
    pub fn post_json_error(&self, url: &str, data: &PhpArray) -> symfony_browser_kit::Error {
        self.throw_exceptions();
        let mut parameters = PhpArray::new();
        parameters.insert("data", Value::from(json(data)));
        match self.client.with_mut(|browser| {
            browser.request(
                "POST",
                url,
                RequestOptions {
                    parameters,
                    ..RequestOptions::default()
                },
            )
        }) {
            Ok(_) => panic!("POST {url} threw nothing"),
            Err(e) => e,
        }
    }

    /// `json_decode($crawler->filter($selector)->first()
    /// ->attr('data-live-props-value'), true)`.
    pub fn live_props(&self, selector: &str) -> PhpArray {
        let props = self
            .crawler()
            .filter(selector)
            .expect("filter")
            .first()
            .attr("data-live-props-value", None)
            .expect("attr")
            .expect("data-live-props-value");
        match decode_assoc(props.as_bytes(), 512, false) {
            Ok(Value::Array(props)) => props,
            other => panic!("live props {props:?}: {other:?}"),
        }
    }

    /// `->interceptRedirects()`.
    pub fn intercept_redirects(&self) -> &Self {
        self.client
            .with_mut(|browser| browser.follow_redirects(false));
        self
    }

    /// `->assertRedirectedTo($expected)`: a redirect, then, followed, the
    /// page `expected`.
    pub fn assert_redirected_to(&self, expected: &str) -> &Self {
        let status = self.status();
        assert!(
            (300..400).contains(&status),
            "Expected redirect status code (3xx), got {status}:\n{}",
            self.content()
        );
        self.client
            .with_mut(|browser| browser.follow_redirect().map(|_| ()))
            .unwrap_or_else(|e| panic!("followRedirect(): {e:?}"));
        self.assert_on(expected)
    }

    /// `->assertStatus($expected)`.
    pub fn assert_status(&self, expected: i64) -> &Self {
        assert_eq!(expected, self.status(), "{}", self.content());
        self
    }

    /// The bytes of the last response's content.
    pub fn content_bytes(&self) -> Vec<u8> {
        self.client.with(|browser| {
            browser
                .get_internal_response()
                .expect("response")
                .get_content()
                .as_bytes()
                .to_vec()
        })
    }

    /// A header of the last response (`null` when it has none).
    pub fn header(&self, header: &str) -> Option<String> {
        self.client.with(|browser| {
            browser
                .get_internal_response()
                .expect("response")
                .get_header(header)
        })
    }

    /// `->assertHeaderEquals($header, $expected)`.
    pub fn assert_header_equals(&self, header: &str, expected: Option<&str>) -> &Self {
        assert_eq!(expected, self.header(header).as_deref(), "header {header}");
        self
    }

    /// `->assertHeaderContains($header, $expected)`.
    pub fn assert_header_contains(&self, header: &str, expected: &str) -> &Self {
        let value = self.client.with(|browser| {
            browser
                .get_internal_response()
                .expect("response")
                .get_header(header)
                .unwrap_or_default()
        });
        assert!(
            value.contains(expected),
            "Expected header {header:?} ({value:?}) to contain {expected:?}"
        );
        self
    }

    /// `->post($url, ...)` that throws (`->throwExceptions()`): what it
    /// throws.
    pub fn post_props_error(&self, url: &str, props: &PhpArray) -> symfony_browser_kit::Error {
        let mut data = PhpArray::new();
        data.insert("props", Value::Array(props.clone()));
        let mut parameters = PhpArray::new();
        parameters.insert("data", Value::from(json(&data)));
        match self.client.with_mut(|browser| {
            browser.request(
                "POST",
                url,
                RequestOptions {
                    parameters,
                    ..RequestOptions::default()
                },
            )
        }) {
            Ok(_) => panic!("POST {url} threw nothing"),
            Err(e) => e,
        }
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

    /// `$client->getCookieJar()`.
    pub fn with_cookie_jar(&self, f: impl FnOnce(&mut CookieJar)) -> &Self {
        self.client.with_mut(|browser| f(browser.get_cookie_jar()));
        self
    }

    /// `->throwExceptions()`.
    pub fn throw_exceptions(&self) -> &Self {
        self.client
            .with_mut(|browser| browser.catch_exceptions(false));
        self
    }

    /// `->assertOn($expected)`: the path (and query) of the last request.
    pub fn assert_on(&self, expected: &str) -> &Self {
        let uri = self.client.with(|browser| {
            browser
                .get_internal_request()
                .expect("request")
                .get_uri()
                .to_owned()
        });
        let path = uri
            .split_once("://")
            .and_then(|(_, rest)| rest.find('/').map(|at| rest[at..].to_owned()))
            .unwrap_or(uri);
        assert_eq!(expected, path);
        self
    }

    /// The elements `selector` selects in the last response.
    fn elements(&self, selector: &str) -> Crawler {
        self.crawler().filter(selector).expect("filter")
    }

    /// `->assertSeeElement($selector)`.
    pub fn assert_see_element(&self, selector: &str) -> &Self {
        assert!(
            self.elements(selector).count() > 0,
            "Expected to see element {selector:?}:\n{}",
            self.content()
        );
        self
    }

    /// `->assertSeeIn($selector, $expected)`.
    pub fn assert_see_in(&self, selector: &str, expected: &str) -> &Self {
        let text = self
            .elements(selector)
            .text(None, true)
            .unwrap_or_else(|e| panic!("text of {selector:?}: {e:?}"));
        assert!(
            text.contains(expected),
            "Expected {selector:?} ({text:?}) to contain {expected:?}"
        );
        self
    }

    /// `->assertElementAttributeContains($selector, $attribute, $expected)`.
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
            .unwrap_or_default();
        assert!(
            value.contains(expected),
            "Expected {selector:?}[{attribute}] ({value:?}) to contain {expected:?}"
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
        let content = self.content();
        assert!(
            content.contains(text),
            "Expected to find {text:?}:\n{content}"
        );
        self
    }

    /// `->assertNotContains($text)`.
    pub fn assert_not_contains(&self, text: &str) -> &Self {
        let content = self.content();
        assert!(
            !content.contains(text),
            "Expected not to find {text:?}:\n{content}"
        );
        self
    }

    /// `->assertElementCount($selector, $count)`.
    pub fn assert_element_count(&self, selector: &str, count: usize) -> &Self {
        let found = self.crawler().filter(selector).expect("filter").count();
        assert_eq!(count, found, "elements matching {selector:?}");
        self
    }

    /// `->assertSee($text)`: Mink's `pageTextContains()`, case-insensitive
    /// and with whitespace runs read as one space. This reads the content,
    /// not only the page text.
    pub fn assert_see(&self, text: &str) -> &Self {
        let content = self.content();
        assert!(see(&content, text), "Expected to see {text:?}:\n{content}");
        self
    }

    /// `->assertNotSee($text)`: Mink's `pageTextNotContains()`.
    pub fn assert_not_see(&self, text: &str) -> &Self {
        let content = self.content();
        assert!(
            !see(&content, text),
            "Expected not to see {text:?}:\n{content}"
        );
        self
    }
}

/// Whether `content` contains `text`, case-insensitive, with whitespace
/// runs read as one space (Mink's `/\s+/u` and `/.../ui`).
fn see(content: &str, text: &str) -> bool {
    let normalize = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    normalize(content).contains(&normalize(text))
}

/// `new InMemoryUser('kevin', 'pass', ['ROLE_USER'])`.
pub fn kevin() -> UserRef {
    InMemoryUser::new(
        Some("kevin"),
        Some("pass"),
        vec!["ROLE_USER".to_owned()],
        true,
    )
    .expect("user")
    .into_ref()
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.foundry.take();
        let _ = self.case.tear_down();
    }
}
