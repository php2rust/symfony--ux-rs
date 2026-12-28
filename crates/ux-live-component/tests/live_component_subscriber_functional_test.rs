//! tests/Functional/EventListener/LiveComponentSubscriberTest.php: live
//! component requests to the test kernel: renders, actions, hooks and
//! embedded templates.
//!
//! Upstream: symfony/ux-live-component tests/Functional/EventListener/LiveComponentSubscriberTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use std::str;

use foundry::factory::Attributes;
use foundry::persistence::functions::persist;
use php_date::DateTimeImmutable;
use php_date::object::DateTime;
use php_value::json::encode;
use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_security_core::user::in_memory_user::InMemoryUser;

use crate::browser::{Browser, http_build_query, json_encode, kevin, urlencode};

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

const ENTITY1: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\Entity1";

#[test]
fn testCanRenderComponentAsHtml() {
    let browser = Browser::with_foundry(CLASS);
    let entity = persist(ENTITY1, Attributes::default()).expect("persist");
    let date = DateTimeImmutable::new("2021-03-05 9:23", None).expect("date");
    let props = dehydrated(
        &browser,
        "component1",
        php_array! {
            "prop1" => Value::Object(entity.clone()),
            "prop2" => DateTime::object(date),
            "prop3" => "value3",
            "prop4" => "value4",
        },
    );
    let Some(Value::Int(id)) = entity.properties().get(&Key::from("id")).cloned() else {
        panic!("Entity1::$id is an int after persist()");
    };

    browser
        .throw_exceptions()
        .post_props("/_components/component1", &props)
        .assert_successful()
        .assert_header_contains("Content-Type", "html")
        .assert_contains(&format!("Prop1: {id}"))
        .assert_contains("Prop2: 2021-03-05 9:23")
        .assert_contains("Prop3: value3")
        .assert_contains("Prop4: (none)");
}

#[test]
fn testWithNullableEntity() {
    let browser = Browser::with_foundry(CLASS);
    let props = dehydrated(&browser, "with_nullable_entity", PhpArray::new());

    browser
        .throw_exceptions()
        .post_props("/_components/with_nullable_entity", &props)
        .assert_successful()
        .assert_contains("Prop1: default");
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
fn testCanRedirectFromComponentAction() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "component2", PhpArray::new());

    browser
        .throw_exceptions()
        .post_props("/_components/component2", &props)
        .assert_successful()
        .intercept_redirects()
        // with no custom header, it redirects like a normal browser
        .post_props("/_components/component2/redirect", &props)
        .assert_redirected_to("/");

    // with custom header, a special 204 is returned
    let mut server = PhpArray::new();
    server.insert(
        "HTTP_ACCEPT",
        Value::from("application/vnd.live-component+html"),
    );
    server.insert("HTTP_X_REQUESTED_WITH", Value::from("XMLHttpRequest"));
    browser
        .post_with_server("/_components/component2/redirect", &props, None, server)
        .assert_status(204)
        .assert_header_equals("Location", Some("/"))
        .assert_header_contains("X-Live-Redirect", "1")
        .assert_header_equals("X-Custom-Header", Some("1"));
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

/// What `postDownloadAction()` gives: the HTML part, the file part and
/// the response's headers.
struct Download {
    html: Vec<u8>,
    file: Vec<u8>,
    headers: Vec<(&'static str, Option<String>)>,
}

impl Download {
    /// `$result['headers']->get($name)`.
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .and_then(|(_, value)| value.as_deref())
    }

    /// `$result['html']` as text.
    fn html(&self) -> String {
        String::from_utf8_lossy(&self.html).into_owned()
    }

    /// `json_decode($result['file'], true)`.
    fn file_json(&self) -> Json {
        serde_json::from_slice(&self.file).expect("json file")
    }
}

/// The headers the download tests read.
const DOWNLOAD_HEADERS: [&str; 6] = [
    "X-Live-Download-Filename",
    "X-Live-Download-Type",
    "X-Live-Html-Length",
    "X-Live-Download-Url",
    "Content-Type",
    "Content-Length",
];

/// `$this->postDownloadAction($action, $props)`.
fn post_download_action(browser: &Browser, action: &str, props: &PhpArray) -> Download {
    browser
        .throw_exceptions()
        .post_props(&format!("/_components/download_file/{action}"), props)
        .assert_status(200);
    let body = browser.content_bytes();
    let headers = DOWNLOAD_HEADERS.map(|name| (name, browser.header(name)));
    let html_length = headers[2]
        .1
        .as_deref()
        .and_then(|length| length.parse::<usize>().ok())
        .unwrap_or(0)
        .min(body.len());
    Download {
        html: body[..html_length].to_vec(),
        file: body[html_length..].to_vec(),
        headers: headers.to_vec(),
    }
}

/// `rawurldecode($string)`.
pub fn rawurldecode(string: &str) -> String {
    let bytes = string.as_bytes();
    let mut decoded = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|hex| str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                at += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// A browser and the dehydrated props of a mounted `download_file`.
fn download_file() -> (Browser, PhpArray) {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "download_file", PhpArray::new());
    (browser, props)
}

#[test]
fn testDownloadRidesAlongTheRenderedComponent() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "download", &props);

    // the HTML part is a real component render, not a stub
    assert!(result.html().contains("data-live-props-value"));
    assert_eq!(json!({"foo": "bar"}), result.file_json());
    assert_eq!(
        "foo.json",
        rawurldecode(result.header("X-Live-Download-Filename").expect("filename"))
    );
    assert_eq!(
        Some("application/json"),
        result.header("X-Live-Download-Type")
    );
    assert_eq!(
        Some("application/vnd.live-component+html"),
        result.header("Content-Type")
    );
}

#[test]
fn testDownloadKeepsStateChangedByTheAction() {
    // the whole point of riding along: the action's LiveProp change survives
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "download", &props);

    assert!(result.html().contains("<span id=\"count\">1</span>"));
}

#[test]
fn testHtmlLengthIsExactSoTheSplitIsLossless() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "download", &props);
    let html_length: usize = result
        .header("X-Live-Html-Length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);

    assert_eq!(html_length, result.html.len());
    // nothing is lost or duplicated between the two parts
    assert_eq!(
        html_length + result.file.len(),
        [result.html.as_slice(), result.file.as_slice()]
            .concat()
            .len()
    );
}

#[test]
fn testDownloadOfBytesThatAreNotValidUtf8() {
    // the split must happen on bytes: decoding first would corrupt this payload
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "downloadBinary", &props);

    assert_eq!(b"\x00\x01\x02\xFF\xFE".as_slice(), result.file.as_slice());
    assert_eq!(5, result.file.len());
}

#[test]
fn testDownloadWithMultibyteHtmlSplitsOnBytesNotCharacters() {
    // the rendered HTML carries a multibyte filename, so a character-based
    // offset would land mid-sequence and shift the file
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "downloadNonAsciiFilename", &props);

    assert_eq!("résumé content".as_bytes(), result.file.as_slice());
    assert_eq!(
        "résumé.txt",
        rawurldecode(result.header("X-Live-Download-Filename").expect("filename"))
    );
}

#[test]
fn testDownloadFilenameIsPercentEncodedForTheHeader() {
    // headers are ASCII-only: encoding sidesteps the RFC 5987 dance entirely
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "downloadNonAsciiFilename", &props);
    let raw = result.header("X-Live-Download-Filename").expect("filename");

    assert_eq!("r%C3%A9sum%C3%A9.txt", raw);
    assert!(raw.bytes().all(|byte| (0x20..=0x7e).contains(&byte)));
}

#[test]
fn testDownloadDefaultsToOctetStream() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "downloadWithoutContentType", &props);

    assert_eq!(
        Some("application/octet-stream"),
        result.header("X-Live-Download-Type")
    );
    assert_eq!(b"plain content".as_slice(), result.file.as_slice());
}

#[test]
fn testDownloadOfEmptyContent() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "downloadEmpty", &props);

    assert_eq!(b"".as_slice(), result.file.as_slice());
    assert_eq!(
        "empty.txt",
        rawurldecode(result.header("X-Live-Download-Filename").expect("filename"))
    );
}

#[test]
fn testActionWithoutDownloadCarriesNoDownloadHeaders() {
    let (browser, props) = download_file();

    browser
        .throw_exceptions()
        .post_props("/_components/download_file/noDownload", &props)
        .assert_status(200)
        .assert_header_equals("X-Live-Html-Length", None)
        .assert_header_equals("X-Live-Download-Filename", None)
        .assert_see_in("#count", "1");
}

#[test]
fn testStreamedDownloadFromAResource() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "streamFromResource", &props);

    assert!(result.html().contains("data-live-props-value"));
    assert_eq!(json!({"foo": "bar"}), result.file_json());
    // the component still re-rendered, exactly like the buffered variant
    assert!(result.html().contains("<span id=\"count\">1</span>"));
}

#[test]
fn testStreamedDownloadFromAClosure() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "streamFromClosure", &props);

    assert_eq!(b"chunk-1chunk-2".as_slice(), result.file.as_slice());
    assert_eq!(
        "chunks.txt",
        rawurldecode(result.header("X-Live-Download-Filename").expect("filename"))
    );
}

#[test]
fn testStreamedDownloadWithSizeCarriesContentLength() {
    // both lengths known: the browser can report progress over the whole body
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "streamFromResource", &props);
    let html_length: usize = result
        .header("X-Live-Html-Length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);

    assert_eq!(
        Some((html_length + result.file.len()).to_string().as_str()),
        result.header("Content-Length")
    );
}

#[test]
fn testStreamedDownloadWithoutSizeOmitsContentLength() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "streamBinaryWithoutSize", &props);

    assert_eq!(None, result.header("Content-Length"));
    // streaming must not corrupt bytes either
    assert_eq!(b"\x00\x01\x02\xFF\xFE".as_slice(), result.file.as_slice());
}

#[test]
fn testStreamedAndBufferedDownloadsProduceTheSameWireFormat() {
    // the client cannot tell the two apart: same headers, same layout
    let (browser, props) = download_file();

    let buffered = post_download_action(&browser, "download", &props);
    let streamed = post_download_action(&browser, "streamFromResource", &props);

    assert_eq!(buffered.file, streamed.file);
    assert_eq!(
        buffered.header("X-Live-Download-Filename"),
        streamed.header("X-Live-Download-Filename")
    );
    assert_eq!(
        buffered.header("X-Live-Html-Length"),
        streamed.header("X-Live-Html-Length")
    );
}

#[test]
fn testDownloadUrlLeavesTheRenderUntouched() {
    // the recommended path: the browser fetches the file itself, nothing rides along
    let (browser, props) = download_file();

    browser
        .throw_exceptions()
        .post_props("/_components/download_file/downloadUrl", &props)
        .assert_status(200)
        .assert_header_equals("X-Live-Download-Url", Some("/downloads/report.csv"))
        .assert_header_equals("X-Live-Html-Length", None)
        .assert_header_equals("X-Live-Download-Filename", None)
        .assert_see_in("#count", "1");
}

#[test]
fn testDownloadFileFromAnSplFileInfo() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "downloadFromSplFileInfo", &props);

    assert_eq!(json!({"foo": "bar"}), result.file_json());
    // no filename was given: it comes from the basename
    assert_eq!(
        "foo.json",
        rawurldecode(result.header("X-Live-Download-Filename").expect("filename"))
    );
}

#[test]
fn testStreamedDownloadFromAGenerator() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "streamFromGenerator", &props);

    assert_eq!(b"part-1part-2".as_slice(), result.file.as_slice());
}

#[test]
fn testDownloadFromALiveListener() {
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "onRefreshRequested", &props);

    assert_eq!(b"from a listener".as_slice(), result.file.as_slice());
    assert!(result.html().contains("<span id=\"count\">1</span>"));
}

#[test]
fn testDownloadFromTheDefaultActionIsRejected() {
    // the default action runs on every re-render: a polling component would otherwise
    // fire a download every few hundred milliseconds
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "download_from_default_action", PhpArray::new());

    let error = browser
        .throw_exceptions()
        .post_props_error("/_components/download_from_default_action", &props);

    assert_eq!("LogicException", error.class());
    assert!(
        error
            .message()
            .contains("cannot be returned from the default action"),
        "{error:?}"
    );
}

#[test]
fn testDownloadAlongsideABrowserEvent() {
    // both ride on the same render: the event lands in the attributes, the file after the HTML
    let (browser, props) = download_file();

    let result = post_download_action(&browser, "downloadAndDispatchBrowserEvent", &props);

    assert_eq!(b"with an event", result.file.as_slice());
    assert!(result.html().contains("data-live-events-to-dispatch-value"));
    assert!(result.html().contains("export:done"));
}

#[test]
fn testAnActionCanStillRedirect() {
    // combining a redirect and a download is impossible by construction now: an action
    // returns one or the other
    let (browser, props) = download_file();
    let mut server = PhpArray::new();
    server.insert(
        "HTTP_ACCEPT",
        Value::from("application/vnd.live-component+html"),
    );
    server.insert("HTTP_X_REQUESTED_WITH", Value::from("XMLHttpRequest"));

    browser
        .throw_exceptions()
        .post_with_server(
            "/_components/download_file/downloadThenRedirect",
            &props,
            None,
            server,
        )
        .assert_status(204)
        .assert_header_contains("X-Live-Redirect", "1")
        .assert_header_equals("X-Live-Html-Length", None);
}

#[test]
fn testDownloadIsNotCarriedOverToTheNextResponse() {
    // the responder is a shared service: a consumed download must not leak
    let (browser, props) = download_file();

    post_download_action(&browser, "download", &props);

    browser
        .throw_exceptions()
        .post_props("/_components/download_file/noDownload", &props)
        .assert_status(200)
        .assert_header_equals("X-Live-Html-Length", None);
}

#[test]
fn testCanInjectSecurityUserIntoAction() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "with_security", PhpArray::new());

    browser
        .acting_as(
            InMemoryUser::new(
                Some("kevin"),
                Some("pass"),
                vec!["ROLE_USER".to_owned()],
                true,
            )
            .expect("user")
            .into_ref(),
        )
        .post_props("/_components/with_security", &props)
        .assert_successful()
        .assert_not_see("username: kevin")
        .throw_exceptions()
        .post_data(
            "/_components/with_security/setUsername",
            &props,
            Some(&PhpArray::new()),
        )
        .assert_successful()
        .assert_see("username: kevin");
}

#[test]
fn testCanHaveControllerAttributes() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "with_security", PhpArray::new());
    let url = format!(
        "/_components/with_security?props={}",
        urlencode(&json_encode(&props))
    );

    browser
        .request("POST", &url, RequestOptions::default())
        .assert_status(401)
        .acting_as(
            InMemoryUser::new(
                Some("kevin"),
                Some("pass"),
                vec!["ROLE_USER".to_owned()],
                true,
            )
            .expect("user")
            .into_ref(),
        )
        .assert_authenticated("kevin")
        .request("POST", &url, RequestOptions::default())
        .assert_successful();
}

#[test]
fn testComponentIsOnlyServedOnTheRouteItIsConfiguredWith() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "alternate_route", PhpArray::new());
    let default_route_props = dehydrated(&browser, "component2", PhpArray::new());
    let mut batch = PhpArray::new();
    batch.insert("props", Value::Array(props.clone()));
    batch.insert("actions", Value::Array(increase_batch()));

    browser
        .post_props("/alt/alternate_route", &props)
        .assert_successful()
        .assert_contains("count: 0")
        .post_props("/alt/alternate_route/increase", &props)
        .assert_successful()
        .assert_contains("count: 1")
        .post_props("/_components/alternate_route", &props)
        .assert_status(404)
        .post_props("/_components/alternate_route/increase", &props)
        .assert_status(404)
        .post_json(
            "/_components/alternate_route/_batch",
            &batch,
            PhpArray::new(),
        )
        .assert_status(404)
        .post_props("/alt/component2", &default_route_props)
        .assert_status(404);
}

/// `[['name' => 'increase']]`.
fn increase_batch() -> PhpArray {
    php_array![php_array! { "name" => "increase" }]
}

#[rstest]
#[case::props_is_a_string("props", Value::from("foo"))]
#[case::props_is_an_integer("props", Value::Int(1))]
#[case::updated_is_a_string("updated", Value::from("foo"))]
#[case::updated_is_an_integer("updated", Value::Int(1))]
#[case::props_from_parent_is_a_string("propsFromParent", Value::from("foo"))]
#[case::props_from_parent_is_an_integer("propsFromParent", Value::Int(1))]
#[case::children_is_a_string("children", Value::from("foo"))]
fn testNonArrayRequestDataIsRejectedWithABadRequest(#[case] key: &str, #[case] value: Value) {
    let browser = Browser::new(CLASS);
    let mut data = PhpArray::new();
    data.insert(
        "props",
        Value::Array(dehydrated(&browser, "component2", PhpArray::new())),
    );
    data.insert(key, value);
    let query: Vec<(&str, String)> = ["props", "updated", "propsFromParent", "children"]
        .into_iter()
        .filter_map(|name| {
            let value = data.get(&Key::from(name))?;
            let json = encode(value, 0, 512).unwrap().json.unwrap();
            Some((name, json))
        })
        .collect();

    browser
        .post_json("/_components/component2", &data, PhpArray::new())
        .assert_status(400)
        .visit(&format!(
            "/_components/component2?{}",
            http_build_query(&query)
        ))
        .assert_status(400);
}

/// `'/_components/$name?'.http_build_query(['props' => json_encode($props)])`.
fn url_with_props(browser: &Browser, name: &str) -> String {
    let props = dehydrated(browser, name, PhpArray::new());
    format!(
        "/_components/{name}?{}",
        http_build_query(&[("props", json_encode(&props))])
    )
}

#[test]
fn testDefaultActionOfComponentWithMethodPostOnlyAcceptsPost() {
    let browser = Browser::new(CLASS);
    let url = url_with_props(&browser, "with_actions");

    browser
        .request("POST", &url, RequestOptions::default())
        .assert_successful();
    for method in ["GET", "HEAD", "PUT", "PATCH", "DELETE", "OPTIONS"] {
        browser
            .request(method, &url, RequestOptions::default())
            .assert_status(405);
    }
}

#[test]
fn testDefaultActionOfComponentWithMethodGetOnlyAcceptsGetAndPost() {
    let browser = Browser::new(CLASS);
    let url = url_with_props(&browser, "component2");

    for method in ["GET", "HEAD", "POST"] {
        browser
            .request(method, &url, RequestOptions::default())
            .assert_successful();
    }
    for method in ["PUT", "PATCH", "DELETE", "OPTIONS"] {
        browser
            .request(method, &url, RequestOptions::default())
            .assert_status(405);
    }
}

#[test]
fn testCannotReachComponentWithItsClassName() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "component2", PhpArray::new());
    // rawurlencode(Component2::class)
    let url =
        "/_components/Symfony%5CUX%5CLiveComponent%5CTests%5CFixtures%5CComponent%5CComponent2";
    let mut batch = PhpArray::new();
    batch.insert("props", Value::Array(props.clone()));
    batch.insert("actions", Value::Array(increase_batch()));

    browser
        .post_props("/_components/component2", &props)
        .assert_successful()
        .post_props(url, &props)
        .assert_status(404)
        .post_props(&format!("{url}/increase"), &props)
        .assert_status(404)
        .post_json(&format!("{url}/_batch"), &batch, PhpArray::new())
        .assert_status(404);
}

#[test]
fn testCannotReachComponentWithTheDefaultActionInItsUrl() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "component2", PhpArray::new());
    let alternate_route_props = dehydrated(&browser, "alternate_route", PhpArray::new());

    browser
        .post_props("/_components/component2", &props)
        .assert_successful()
        .post_props("/_components/component2/get", &props)
        .assert_status(404)
        .post_props("/_components/component2%2Fget", &props)
        .assert_status(404)
        .post_props("/_components/component2/%67et", &props)
        .assert_status(404)
        .post_props("/alt/alternate_route", &alternate_route_props)
        .assert_successful()
        .post_props("/alt/alternate_route/get", &alternate_route_props)
        .assert_status(404);
}

#[test]
fn testUnprocessableEntityBeforeTheActionDoesNotRenderComponent() {
    let browser = Browser::new(CLASS);
    let props = dehydrated(&browser, "with_security", PhpArray::new());
    let batch = |actions: &[&str]| {
        php_array! {
            "props" => props.clone(),
            "actions" => Value::Array(PhpArray::list(
                actions
                    .iter()
                    .map(|name| Value::Array(php_array! { "name" => *name })),
            )),
        }
    };

    browser
        .post_props("/_components/with_security/goToPage?page=abc", &props)
        .assert_status(422)
        .assert_not_contains("Successful.")
        .post_json(
            "/_components/with_security/_batch?page=abc",
            &batch(&["goToPage"]),
            PhpArray::new(),
        )
        .assert_status(422)
        .assert_not_contains("Successful.")
        .acting_as(kevin())
        .post_json(
            "/_components/with_security/_batch?page=abc",
            &batch(&["setUsername", "goToPage"]),
            PhpArray::new(),
        )
        .assert_status(422)
        .assert_not_contains("Successful.");
}
