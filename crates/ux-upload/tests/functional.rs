//! `UploadClientTrait`: drives the form of the test application and the
//! endpoints of the package the way the browser controller does.
//!
//! Upstream: symfony/ux-upload tests/Functional/UploadClientTrait.php

mod upload_over_http_test;
mod upload_security_test;

use std::cell::RefCell;
use std::io::Write as _;

use php_value::{PhpArray, PhpString, Value, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dom_crawler::Crawler;
use symfony_dom_crawler::abstract_uri_element::UriElement as _;
use symfony_dom_crawler::field::FormField;
use symfony_dom_crawler::form::Form;
use symfony_dom_crawler::form_field_registry::Entry;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods as _;
use symfony_framework_bundle::test::web_test_case::SharedClient;
use symfony_framework_bundle::test::{TestContainer, WebTestCase};
use symfony_http_foundation::uploaded_file::UploadedFile as HttpUploadedFile;
use tempfile::NamedTempFile;

use crate::helpers::{field, hash, json, json_encode, text};
use crate::test_kernel::{Hooks, kernel_test_case};

/// A `KernelBrowser` on the test application.
struct UploadClient {
    case: WebTestCase<Hooks>,
    client: SharedClient,
    temporary_files: RefCell<Vec<NamedTempFile>>,
}

impl UploadClient {
    /// `static::createClient()`.
    fn new() -> Self {
        Self::with_options(&PhpArray::new())
    }

    /// `static::createClient($options)`.
    fn with_options(options: &PhpArray) -> Self {
        let case = WebTestCase::new(kernel_test_case());
        let client = case.create_client(options, &PhpArray::new()).unwrap();
        Self {
            case,
            client,
            temporary_files: RefCell::default(),
        }
    }

    /// `setServerParameter('HTTP_X_TEST_OWNER', $owner)`.
    fn set_owner(&self, owner: &str) {
        self.client
            .with_mut(|browser| browser.set_server_parameter("HTTP_X_TEST_OWNER", owner));
    }

    fn request(&self, method: &str, uri: &str, options: RequestOptions) -> Crawler {
        self.client
            .with_mut(|browser| browser.request(method, uri, options))
            .unwrap_or_else(|error| panic!("{method} {uri}: {error:?}"))
    }

    fn status(&self) -> i64 {
        self.client
            .with(|browser| browser.get_internal_response().unwrap().get_status_code())
    }

    #[track_caller]
    fn assert_status(&self, expected: i64) {
        assert_eq!(self.status(), expected, "{}", self.content());
    }

    fn content(&self) -> String {
        self.client.with(|browser| {
            let response = browser.get_internal_response().unwrap();
            response.get_content().to_string_lossy().into_owned()
        })
    }

    /// `decode($client)`.
    fn decode(&self) -> PhpArray {
        json(self.content())
    }

    /// `static::getContainer()->get($id)`.
    fn service(&self, id: &str) -> Value {
        let container = self.case.get_container().unwrap();
        TestContainer::from_value(&container)
            .unwrap()
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    }

    fn profile_page(&self) -> Crawler {
        self.client
            .with_mut(|browser| browser.catch_exceptions(false));
        let page = self.request("GET", "/profile", RequestOptions::default());
        self.assert_status(200);
        page
    }

    fn direct_upload(&self, page: &Crawler, field_name: &str, file: &FileToSend<'_>) -> PhpArray {
        let tokens = Tokens::of(page, field_name);
        let parameters = php_array! {
            "filename" => file.name,
            "fileSize" => file.size(),
            "mimeType" => file.mime_type,
            "digest" => hash("sha256", file.content),
            "policyToken" => tokens.policy.as_str(),
        };
        self.send_file(parameters, file, Some(&tokens.csrf));
        self.decode()
    }

    /// `POST /_ux/upload` with the file.
    fn send_file(&self, parameters: PhpArray, file: &FileToSend<'_>, csrf: Option<&str>) {
        let mut server = PhpArray::new();
        if let Some(csrf) = csrf {
            server.insert("HTTP_X_CSRF_TOKEN", Value::from(csrf));
        }
        let options = RequestOptions {
            parameters,
            files: php_array! { "file" => self.file(file) },
            server,
            ..RequestOptions::default()
        };
        self.request("POST", "/_ux/upload", options);
    }

    /// Submits the profile form the way the Stimulus controller leaves it:
    /// the token field is sent, the file input is not.
    fn submit_profile_form(&self, page: &Crawler, values: &[(&str, &str)]) -> Crawler {
        let form = profile_form(page);
        let mut parameters = form.get_php_values();
        let mut profile = match field(&parameters, "profile") {
            Value::Array(profile) => profile,
            _ => PhpArray::new(),
        };
        for (name, value) in values {
            profile.insert(*name, Value::from(*value));
        }
        parameters.insert("profile", Value::Array(profile));
        let options = RequestOptions {
            parameters,
            ..RequestOptions::default()
        };
        self.request(&form.get_method(), &form.get_uri().unwrap(), options)
    }

    /// `$client->submit($form)`.
    fn submit(&self, form: Form) -> Crawler {
        self.client
            .with_mut(|browser| browser.submit(form, &PhpArray::new(), PhpArray::new()))
            .unwrap()
    }

    fn json(&self, method: &str, uri: &str, csrf: Option<&str>, body: PhpArray) -> PhpArray {
        let mut server = php_array! { "CONTENT_TYPE" => "application/json" };
        if let Some(csrf) = csrf {
            server.insert("HTTP_X_CSRF_TOKEN", Value::from(csrf));
        }
        let options = RequestOptions {
            server,
            content: Some(PhpString::from(json_encode(body))),
            ..RequestOptions::default()
        };
        self.request(method, uri, options);
        self.decode()
    }

    /// The path of a new temporary file.
    fn path(&self, content: &[u8]) -> String {
        let mut file = tempfile::Builder::new()
            .prefix("ux-upload-functional-")
            .tempfile()
            .unwrap();
        file.write_all(content).unwrap();
        file.flush().unwrap();
        let path = file.path().to_str().unwrap().to_owned();
        self.temporary_files.borrow_mut().push(file);
        path
    }

    fn file(&self, file: &FileToSend<'_>) -> Value {
        let path = self.path(file.content);
        let mime_type = Some(PhpString::from(file.mime_type));
        let file = HttpUploadedFile::new(path.as_str(), file.name, mime_type, None, true);
        Value::new_object(file.unwrap())
    }
}

impl Drop for UploadClient {
    fn drop(&mut self) {
        let _ = self.case.tear_down();
    }
}

/// The file of an upload.
struct FileToSend<'a> {
    name: &'a str,
    mime_type: &'a str,
    content: &'a [u8],
}

impl FileToSend<'_> {
    fn size(&self) -> i64 {
        i64::try_from(self.content.len()).unwrap()
    }
}

/// `field($page, $name)`: the tokens of a field of the form.
struct Tokens {
    csrf: String,
    policy: String,
}

impl Tokens {
    fn of(page: &Crawler, name: &str) -> Self {
        let widget = page
            .filter(&format!("input[name=\"profile[{name}]\"]"))
            .unwrap()
            .closest("[data-controller=\"symfony--ux-upload--upload\"]")
            .unwrap()
            .expect("the field is in a widget");
        let token = |name: &str| {
            let attribute = format!("data-symfony--ux-upload--upload-{name}-token-value");
            widget.attr(&attribute, None).unwrap().unwrap_or_default()
        };
        Self {
            csrf: token("csrf"),
            policy: token("policy"),
        }
    }
}

fn profile_form(page: &Crawler) -> Form {
    page.filter("form[name=\"profile\"]")
        .unwrap()
        .form(None, None)
        .unwrap()
}

/// `$form[$name]->upload($path)`.
fn upload_to(form: &mut Form, name: &str, path: &str) {
    let field = form.get_mut(name).unwrap();
    let Some(FormField::File(field)) = Entry::as_field_mut(field) else {
        panic!("{name} is not a file field");
    };
    field.upload(&Value::from(path)).unwrap();
}

fn upload_value(token: &str) -> String {
    json_encode(php_array! { "token" => token })
}

/// The text of `$array[$key]`.
fn string(array: &PhpArray, key: &str) -> String {
    text(Some(&field(array, key)))
}

/// The value of the hidden token field after a submission.
fn kept_value(page: &Crawler) -> String {
    page.filter("input[type=\"hidden\"][name=\"profile[document]\"]")
        .unwrap()
        .attr("value", None)
        .unwrap()
        .unwrap_or_default()
}
