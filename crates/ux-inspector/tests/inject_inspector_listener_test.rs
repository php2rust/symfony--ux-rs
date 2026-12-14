//! Port of symfony/ux-inspector
//! tests/EventListener/InjectInspectorListenerTest.php.
//!
//! The stubs of upstream's `createStub()` are Rust types: a kernel the
//! listener never calls and a URL generator that returns a URL or throws
//! a `RouteNotFoundException`. Upstream's `Dom\HTMLDocument` checks (an
//! HTML5 parser and `querySelectorAll()`) run on the `scraper` crate,
//! which parses with html5ever, an HTML5 parser of the same standard.
//!
//! Upstream: symfony/ux-inspector tests/EventListener/InjectInspectorListenerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the listener and the kernel are shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::html::htmlspecialchars;
use php_value::json::{JSON_THROW_ON_ERROR, encode};
use php_value::{Handle, PhpArray, Value, php_array};
use rstest::rstest;
use scraper::{Html, Selector};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};
use symfony_ux_inspector::error::Error;
use symfony_ux_inspector::event_listener::inject_inspector_listener::{
    InjectInspectorListener, ROUTE_NOT_FOUND_EXCEPTION, UrlGeneratorInterface,
};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

/// `$this->createStub(KernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        unreachable!("the listener does not call the kernel")
    }
}

/// A `UrlGeneratorInterface` stub: `generate()` returns the URL, or
/// throws a `RouteNotFoundException`.
#[derive(Debug)]
enum StubGenerator {
    Returns(String),
    ThrowsRouteNotFound,
}

impl UrlGeneratorInterface for StubGenerator {
    fn generate(&self, _name: &str) -> Result<String, Error> {
        match self {
            Self::Returns(url) => Ok(url.clone()),
            Self::ThrowsRouteNotFound => Err(Error::new(
                ROUTE_NOT_FOUND_EXCEPTION,
                "Route \"_ux_inspector_script\" does not exist.".to_owned(),
            )),
        }
    }
}

/// `createResponseEvent($response, $requestType, $request)`.
fn create_response_event(
    response: &ResponseHandle,
    request_type: i64,
    request: Option<Request>,
) -> ResponseEvent {
    let kernel: KernelRef = Arc::new(StubKernel);
    let request = Handle::new(request.unwrap_or_default());
    ResponseEvent::new(kernel, request, request_type, response.clone(), None)
}

/// `createUrlGenerator($url)`.
fn create_url_generator(url: &str) -> Arc<dyn UrlGeneratorInterface> {
    Arc::new(StubGenerator::Returns(url.to_owned()))
}

/// The default generator: `/_ux/inspector.js`.
fn default_generator() -> Arc<dyn UrlGeneratorInterface> {
    create_url_generator("/_ux/inspector.js")
}

/// `createDefaultConfig()`.
fn create_default_config() -> Value {
    Value::Array(php_array!["ignore_selectors" => PhpArray::new()])
}

/// `new InjectInspectorListener($generator, $enabled, $config,
/// $excludePaths)`.
fn new_listener(
    generator: Arc<dyn UrlGeneratorInterface>,
    enabled: bool,
    config: Value,
    exclude_paths: &[&str],
) -> InjectInspectorListener {
    InjectInspectorListener::new(
        generator,
        enabled,
        config,
        exclude_paths.iter().map(|p| (*p).to_owned()).collect(),
    )
}

/// `createListener($excludePaths)`.
fn create_listener(exclude_paths: &[&str]) -> InjectInspectorListener {
    new_listener(
        default_generator(),
        true,
        create_default_config(),
        exclude_paths,
    )
}

/// `new Response($content)` with headers.
fn response_with(content: &str, headers: &[(&str, &str)]) -> ResponseHandle {
    let bag = ResponseHeaderBag::new(headers.iter().copied()).unwrap();
    Handle::new(Response::new(Some(content), 200, bag).unwrap())
}

/// `createHtmlResponse($content)`.
fn create_html_response(content: &str) -> ResponseHandle {
    response_with(content, &[("Content-Type", "text/html; charset=UTF-8")])
}

/// `$response->getContent()`, `None` for `false`.
fn content(response: &ResponseHandle) -> Option<String> {
    response.with(|r| r.get_content().map(|c| c.to_string_lossy().into_owned()))
}

/// `(string) $response->getContent()`.
fn text(response: &ResponseHandle) -> String {
    content(response).unwrap_or_default()
}

/// `Request::create($uri)`.
fn request(uri: &str) -> Request {
    Request::create(uri).unwrap()
}

/// `$request->headers->set($name, $value)` on a `new Request()`.
fn request_with_header(name: &str, value: &str) -> Request {
    let mut request = Request::default();
    request
        .headers_mut()
        .set(name.as_bytes(), value, true)
        .unwrap();
    request
}

/// `strpos($haystack, $needle)`.
fn strpos(haystack: &str, needle: &str) -> usize {
    haystack.find(needle).unwrap()
}

/// `count($document->querySelectorAll($selector))` of
/// `Dom\HTMLDocument::createFromString($html, LIBXML_NOERROR)`.
fn count(html: &str, selector: &str) -> usize {
    Html::parse_document(html)
        .select(&Selector::parse(selector).unwrap())
        .count()
}

/// The script the listener puts before `</head>`.
const SCRIPT: &str = "\n        <script type=\"module\" src=\"/_ux/inspector.js\"></script>\n";

#[test]
fn testDoesNotInjectWhenDisabled() {
    let listener = new_listener(default_generator(), false, create_default_config(), &[]);
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    assert!(!text(&response).contains("ux-inspector"));
    assert_eq!("<html><body></body></html>", text(&response));
}

#[test]
fn testDoesNotInjectForSubRequests() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, SUB_REQUEST, None);

    listener.invoke(&event).unwrap();

    assert!(!text(&response).contains("ux-inspector"));
}

#[test]
fn testDoesNotInjectForNonHtmlResponse() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = response_with(r#"{"data": true}"#, &[("Content-Type", "application/json")]);
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    assert_eq!(r#"{"data": true}"#, text(&response));
}

#[test]
fn testDoesNotInjectWhenContentIsFalse() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    // StreamedResponse::getContent() returns false -- there is nothing to inject into.
    let mut streamed = streamed_response::new(
        CallbackOrChunks::Callback(Arc::new(|| Ok(()))),
        200,
        ResponseHeaderBag::empty(),
    )
    .unwrap();
    streamed
        .headers_mut()
        .set(b"Content-Type", "text/html", true)
        .unwrap();
    let response = Handle::new(streamed);
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    assert_eq!(None, content(&response));
}

#[test]
fn testDoesNotInjectWhenNoBodyTag() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = create_html_response("<html><head><title>No body</title></head></html>");
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    assert!(!text(&response).contains("ux-inspector"));
    assert_eq!(
        "<html><head><title>No body</title></head></html>",
        text(&response)
    );
}

#[test]
fn testInjectsScriptBeforeElementWhenHeadIsAbsent() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = create_html_response("<html><body><h1>Hello</h1></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    let content = content(&response).unwrap();
    assert!(content.contains("<ux-inspector"));
    assert!(content.contains("data-turbo-permanent"));
    assert!(content.contains(r#"id="ux-inspector""#));
    assert!(content.contains(r#"<script type="module" src="/_ux/inspector.js"></script>"#));
    assert!(!content.contains("import "));
    assert!(content.contains("</body>"));

    // The element must appear before </body>.
    let element_pos = content.find("<ux-inspector").unwrap();
    let body_pos = content.to_ascii_lowercase().rfind("</body>").unwrap();
    assert!(element_pos < body_pos);
}

#[test]
fn testInjectsScriptInHeadAndPermanentElementInBody() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = create_html_response("<html><HEAD></HEAD><body><h1>Hello</h1></body></html>");
    response.with_mut(|r| r.headers_mut().set(b"Content-Length", "75", true).unwrap());
    listener
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    let content = content(&response).unwrap();
    assert!(content.contains(r#"<script type="module" src="/_ux/inspector.js"></script>"#));
    assert!(!content.contains("importmap"));
    assert!(strpos(&content, "<script") < strpos(&content, "</HEAD>"));
    assert!(strpos(&content, "<ux-inspector") > strpos(&content, "<body>"));
    assert!(strpos(&content, "<ux-inspector") < strpos(&content, "</body>"));
    assert!(!response.with(|r| r.headers().has("Content-Length")));
}

#[test]
fn testInjectedElementContainsConfigAsDataAttribute() {
    let config = Value::Array(php_array![
        "ignore_selectors" => PhpArray::list([Value::from(".no-inspect")]),
    ]);
    let listener = new_listener(default_generator(), true, config.clone(), &[]);
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    let content = content(&response).unwrap();
    assert!(content.contains("data-config=\""));
    // Config is HTML-encoded in the attribute
    let expected_json = encode(&config, JSON_THROW_ON_ERROR, 512)
        .unwrap()
        .json
        .unwrap();
    let expected_attr = String::from_utf8(htmlspecialchars(expected_json.as_bytes())).unwrap();
    assert!(content.contains(&expected_attr));
}

#[test]
fn testEscapesGeneratedScriptUrl() {
    let js_url = r#"/assets/inspector.js?value="><script>alert(1)</script>&quote='"#;
    let listener = new_listener(
        create_url_generator(js_url),
        true,
        create_default_config(),
        &[],
    );
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    let content = content(&response).unwrap();
    let escaped = String::from_utf8(htmlspecialchars(js_url.as_bytes())).unwrap();
    assert!(content.contains(&format!("src=\"{escaped}\"")));
    assert!(!content.contains(js_url));
}

#[test]
fn testInjectedScriptIncludesComment() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    let content = content(&response).unwrap();
    assert!(content.contains("<!-- UX Inspector -->"));
}

#[test]
fn testDoesNotInjectForContentTypeWithoutHtml() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = response_with(
        "<xml><body></body></xml>",
        &[("Content-Type", "application/xml")],
    );
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    assert!(!text(&response).contains("ux-inspector"));
}

#[test]
fn testCaseInsensitiveBodyTagMatch() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = create_html_response("<html><BODY><h1>Hello</h1></BODY></html>");
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    let content = content(&response).unwrap();
    assert!(content.contains("<ux-inspector"));
}

#[test]
fn testDoesNotInjectForTurboFrameRequest() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = create_html_response(
        r#"<html><body><turbo-frame id="main">content</turbo-frame></body></html>"#,
    );
    let request = request_with_header("Turbo-Frame", "main");
    let event = create_response_event(&response, MAIN_REQUEST, Some(request));

    listener.invoke(&event).unwrap();

    assert!(!text(&response).contains("ux-inspector"));
}

#[test]
fn testDoesNotInjectForTurboStreamResponse() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = response_with(
        r#"<turbo-stream action="replace" target="msg"><template><p>Updated</p></template></turbo-stream>"#,
        &[("Content-Type", "text/vnd.turbo-stream.html; charset=UTF-8")],
    );
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    assert!(!text(&response).contains("ux-inspector"));
}

#[test]
fn testDoesNotInjectWhenInspectorAlreadyPresent() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = create_html_response(
        r#"<html><body><ux-inspector id="ux-inspector"></ux-inspector></body></html>"#,
    );
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    // Should not have a second ux-inspector element
    let content = content(&response).unwrap();
    assert_eq!(1, content.matches("<ux-inspector").count());
}

#[test]
fn testStillInjectsForHtmlWithCharset() {
    let listener = new_listener(default_generator(), true, create_default_config(), &[]);
    let response = response_with(
        "<html><body></body></html>",
        &[("Content-Type", "text/html; charset=UTF-8")],
    );
    let event = create_response_event(&response, MAIN_REQUEST, None);

    listener.invoke(&event).unwrap();

    assert!(text(&response).contains("<ux-inspector"));
}

#[test]
fn testDoesNotInjectForExcludedPath() {
    let listener = new_listener(
        default_generator(),
        true,
        create_default_config(),
        &["/_profiler", "/_wdt"],
    );
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, Some(request("/_profiler/abc123")));

    listener.invoke(&event).unwrap();

    assert!(!text(&response).contains("ux-inspector"));
}

#[test]
fn testDoesNotInjectForExactExcludedPath() {
    let listener = new_listener(
        default_generator(),
        true,
        create_default_config(),
        &["/_wdt"],
    );
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, Some(request("/_wdt")));

    listener.invoke(&event).unwrap();

    assert!(!text(&response).contains("ux-inspector"));
}

#[rstest]
#[case::exact_path("/_profiler", true)]
#[case::trailing_slash("/_profiler/", true)]
#[case::child_path("/_profiler/abc123", true)]
#[case::different_segment("/_profilerfoo", false)]
fn testExcludedPrefixWithTrailingSlash(#[case] path: &str, #[case] excluded: bool) {
    let listener = new_listener(
        default_generator(),
        true,
        create_default_config(),
        &["/_profiler/"],
    );
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, Some(request(path)));

    listener.invoke(&event).unwrap();

    assert_eq!(!excluded, text(&response).contains("<ux-inspector"));
}

#[test]
fn testInjectsForNonExcludedPath() {
    let listener = new_listener(
        default_generator(),
        true,
        create_default_config(),
        &["/_profiler", "/_wdt"],
    );
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, Some(request("/dashboard")));

    listener.invoke(&event).unwrap();

    assert!(text(&response).contains("<ux-inspector"));
}

#[test]
fn testSegmentAwareExcludeDoesNotMatchPartialPrefix() {
    let listener = new_listener(
        default_generator(),
        true,
        create_default_config(),
        &["/_wdt"],
    );
    let response = create_html_response("<html><body></body></html>");
    let event = create_response_event(&response, MAIN_REQUEST, Some(request("/_wdtfoo")));

    listener.invoke(&event).unwrap();

    assert!(text(&response).contains("<ux-inspector"));
}

#[test]
fn testDoesNotInjectIntoXmlHttpRequests() {
    let request = request_with_header("X-Requested-With", "XMLHttpRequest");
    let listener = create_listener(&[]);
    let response = create_html_response("<html><body></body></html>");

    listener
        .invoke(&create_response_event(
            &response,
            MAIN_REQUEST,
            Some(request),
        ))
        .unwrap();

    assert!(!text(&response).contains("<ux-inspector"));
}

#[test]
fn testDoesNotInjectIntoRedirections() {
    let listener = create_listener(&[]);
    let mut redirect: Response =
        RedirectResponse::new("/somewhere", 302, Vec::<(&str, &str)>::new())
            .unwrap()
            .into();
    redirect
        .headers_mut()
        .set(b"Content-Type", "text/html; charset=UTF-8", true)
        .unwrap();
    redirect
        .set_content(Some("<html><body></body></html>".into()))
        .unwrap();
    let response = Handle::new(redirect);

    listener
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert!(!text(&response).contains("<ux-inspector"));
}

#[test]
fn testDoesNotInjectWhenRequestFormatIsNotHtml() {
    let mut request = Request::default();
    request.set_request_format(Some("json".into()));
    let listener = create_listener(&[]);
    let response = create_html_response("<html><body></body></html>");

    listener
        .invoke(&create_response_event(
            &response,
            MAIN_REQUEST,
            Some(request),
        ))
        .unwrap();

    assert!(!text(&response).contains("<ux-inspector"));
}

#[rstest]
#[case::bare_disposition("attachment")]
#[case::mixed_case_and_whitespace(" \tAtTaChMeNt \t")]
#[case::with_filename(r#"attachment; filename="report.html""#)]
#[case::space_before_parameter(r#"attachment ; filename="report.html""#)]
fn testDoesNotInjectIntoDownloads(#[case] disposition: &str) {
    let listener = create_listener(&[]);
    let response = create_html_response("<html><body></body></html>");
    response.with_mut(|r| {
        r.headers_mut()
            .set(b"Content-Disposition", disposition, true)
            .unwrap();
    });
    let original = content(&response);

    listener
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert_eq!(original, content(&response));
}

#[test]
fn testInlineFilenameDoesNotDetermineDisposition() {
    let response = create_html_response("<html><body></body></html>");
    response.with_mut(|r| {
        r.headers_mut()
            .set(
                b"Content-Disposition",
                r#"inline; filename="attachment; report.html""#,
                true,
            )
            .unwrap();
    });

    create_listener(&[])
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert!(text(&response).contains("<ux-inspector"));
}

#[test]
fn testDoesNotInjectWhenTheScriptRouteIsNotImported() {
    // Registering the bundle without importing its routes must disable the
    // inspector, not turn every HTML page into a 500.
    let listener = new_listener(
        Arc::new(StubGenerator::ThrowsRouteNotFound),
        true,
        create_default_config(),
        &[],
    );
    let response = create_html_response("<html><head></head><body></body></html>");

    listener
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert_eq!("<html><head></head><body></body></html>", text(&response));
}

#[test]
fn testInjectsScriptIntoTheFirstHeadNotALaterLiteralOne() {
    // A literal </head> in the body is ignored by the HTML parser, so the
    // script must go to the first one or it ends up as visible page text.
    let listener = create_listener(&[]);
    let response = create_html_response(
        "<html><head></head><body><textarea>layout: </head></textarea></body></html>",
    );

    listener
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    let content = content(&response).unwrap();
    assert!(content.contains(
        "<head>\n        <script type=\"module\" src=\"/_ux/inspector.js\"></script>\n</head>"
    ));
    assert!(content.contains("<textarea>layout: </head></textarea>"));
}

#[rstest]
#[case::script_contents(
    r#"<script>const markup = "</head> <ux-inspector>";</script>"#,
    "Hello",
    ""
)]
#[case::head_comment("<!-- literal </head> -->", "Hello", "")]
#[case::style_contents(r#"<style>body::before { content: "</head>"; }</style>"#, "Hello", "")]
#[case::title_contents("<title>Literal </head></title>", "Hello", "")]
#[case::quoted_attribute(r#"<meta content="before > </head> after">"#, "Hello", "")]
#[case::single_quoted_attribute("<meta content='before > </head> after'>", "Hello", "")]
#[case::textarea_contents("", "<textarea>Literal </head> </body> <ux-inspector></textarea>", "")]
#[case::body_comment("", "<!-- literal </body> -->", "")]
#[case::trailing_comment("", "Hello", "<!-- literal </body> -->")]
#[case::inert_template(
    "",
    "<template><template></body></template></head><ux-inspector></ux-inspector></template>",
    ""
)]
fn testInjectionPreservesLiteralMarkup(#[case] head: &str, #[case] body: &str, #[case] tail: &str) {
    let html = format!("<!DOCTYPE html><html><head>{head}</head><body>{body}</body></html>{tail}");
    let response = create_html_response(&html);

    create_listener(&[])
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    let content = content(&response).unwrap();
    assert!(content.contains(&format!("<head>{head}{SCRIPT}</head>")));
    assert!(content.contains(&format!("<body>{body}")));
    assert!(content.ends_with(&format!("</body></html>{tail}")));
    let element = regex_lite_remove_element(&content.replace(SCRIPT, ""));
    assert_eq!(html, element);

    // class_exists(\Dom\HTMLDocument::class) is true on PHP 8.4.
    assert_eq!(1, count(&content, r#"head > script[type="module"]"#));
    assert_eq!(1, count(&content, "body > ux-inspector"));
}

/// `preg_replace('~\n<!-- UX Inspector -->\n<ux-inspector [^>]+></ux-inspector>\n~', '', $content)`.
fn regex_lite_remove_element(content: &str) -> String {
    let pattern =
        php_pcre::Pcre::new(b"~\\n<!-- UX Inspector -->\\n<ux-inspector [^>]+></ux-inspector>\\n~")
            .unwrap();
    String::from_utf8(pattern.replace(content.as_bytes(), b"").unwrap()).unwrap()
}

#[test]
fn testQuotedDeclarationDoesNotSupplyAnInjectionPoint() {
    let declaration = r#"<!DOCTYPE html PUBLIC "literal > </head>" "about:legacy-compat">"#;
    let response = create_html_response(&format!(
        "{declaration}<html><head></head><body>Hello</body></html>"
    ));

    create_listener(&[])
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert!(text(&response).starts_with(&format!("{declaration}<html><head>\n        <script ")));
}

#[test]
fn testFallsBackToBodyWhenHeadIsOnlyAStrayClosingTag() {
    let html = "<html><body><p>Hello</p></head></body></html>";
    let response = create_html_response(html);

    create_listener(&[])
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert!(text(&response).starts_with("<html><body><p>Hello</p></head>\n        <script "));
}

#[test]
fn testDetectsAnExistingInspectorTagCaseInsensitively() {
    let html = "<html><head></head><body><UX-INSPECTOR></UX-INSPECTOR></body></html>";
    let response = create_html_response(html);

    create_listener(&[])
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert_eq!(html, text(&response));
}

#[test]
fn testDoesNotInjectWhenBodyClosingTagIsOnlyRawText() {
    let html = "<html><body><textarea>Literal </body></textarea>";
    let response = create_html_response(html);

    create_listener(&[])
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert_eq!(html, text(&response));
}

#[rstest]
#[case::closing_tag_alone("<section>Fragment</section></body>")]
#[case::head_without_body_opening("<html><head></head><main>Fragment</main></body></html>")]
#[case::opening_without_closing("<html><body><main>Fragment</main></html>")]
#[case::closing_before_opening("</body><body>Fragment")]
#[case::opening_in_script(r#"<script>const markup = "<body>";</script>Fragment</body>"#)]
#[case::opening_in_template("<template><body>Example</template>Fragment</body>")]
#[case::opening_in_attribute(r#"<section data-markup="<body>">Fragment</section></body>"#)]
#[case::opening_in_comment("<!-- <body> -->Fragment</body>")]
fn testDoesNotInjectWithoutARealBodyPair(#[case] html: &str) {
    let response = create_html_response(html);

    create_listener(&[])
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    assert_eq!(html, text(&response));
}

#[test]
fn testInjectsIntoARealBodyPairWithoutHead() {
    let response = create_html_response("<html><body><main>Hello</main></body></html>");

    create_listener(&[])
        .invoke(&create_response_event(&response, MAIN_REQUEST, None))
        .unwrap();

    let content = content(&response).unwrap();
    assert!(content.starts_with("<html><body><main>Hello</main>\n        <script "));
    assert!(content.ends_with("</body></html>"));
    // class_exists(\Dom\HTMLDocument::class) is true on PHP 8.4.
    assert_eq!(1, count(&content, r#"body > script[type="module"]"#));
    assert_eq!(1, count(&content, "body > ux-inspector"));
}

#[test]
fn testDoesNotInjectIntoFragments() {
    let listener = create_listener(&["/_fragment"]);
    let response = create_html_response("<html><body></body></html>");

    listener
        .invoke(&create_response_event(
            &response,
            MAIN_REQUEST,
            Some(request("/_fragment?_path=x")),
        ))
        .unwrap();

    assert!(!text(&response).contains("<ux-inspector"));
}
