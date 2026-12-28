//! Port of tests/Bridge/Mercure/MercureStreamSourceRendererTest.php: the
//! cases of its data providers are the recorded ones
//! (`data/create_template.json`).
//!
//! Upstream: symfony/ux-turbo tests/Bridge/Mercure/MercureStreamSourceRendererTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the renderer takes the environment as Rc and its logger as Arc"
)]

use std::rc::Rc;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use mercure::authorization::COOKIES_ATTRIBUTE;
use mercure::exception::Error as MercureError;
use mercure_bundle::service_objects::hub_of;
use php_value::{Key, PhpArray, Value, php_array};
use psr_log::{ContextValue, LogLevel, LoggerInterface};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_error_handler::buffering_logger::BufferingLogger;
use symfony_http_foundation::cookie_object::CookieObject;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_turbo::bridge::mercure::mercure_stream_source_renderer::MercureStreamSourceRenderer;
use symfony_ux_turbo::bridge::mercure::topic_resolver::TopicResolver;
use symfony_ux_turbo::broadcaster::id_accessor::IdAccessor;
use symfony_ux_turbo::error::Error;
use symfony_ux_turbo::stream_source_renderer_interface::StreamSourceRendererInterface as _;

use crate::kernel_templates::{Case, case, render, render_in, service};
use crate::test_kernel::{kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\Turbo\\Tests\\Bridge\\Mercure\\MercureStreamSourceRendererTest";

/// Case `index` of `provider`, rendered.
fn assert_case(provider: &str, index: usize) {
    let case = case(
        &format!("MercureStreamSourceRendererTest::{provider}"),
        index,
    );
    assert_eq!(
        Ok(case.expected.expect("expected")),
        render(CLASS, &case.template, case.context)
    );
}

#[rstest]
#[case::string_topic_public(0)]
#[case::string_topic_private(1)]
#[case::class_name_single_backslash(2)]
#[case::class_name_double_backslash(3)]
#[case::entity_topic(4)]
#[case::array_of_topics(5)]
#[case::duplicate_topics(6)]
#[case::attributes(7)]
#[case::attributes_and_private(8)]
#[case::attribute_values_resolved_like_html_attr(9)]
#[case::escaped_attribute_values(10)]
#[case::escaped_attribute_names(11)]
#[case::component(12)]
#[case::component_with_attributes(13)]
fn testRenderTurboStreamFrom(#[case] index: usize) {
    assert_case("provideTestCases", index);
}

#[rstest]
#[case::string_topic(0)]
#[case::entity_topic(1)]
#[case::class_name(2)]
#[case::topics_and_a_class_name(3)]
#[case::private(4)]
#[case::private_class_name(5)]
fn testRenderTurboStreamFromWithProtocolV1(#[case] index: usize) {
    assert_case("provideProtocolV1TestCases", index);
}

#[test]
fn testRenderTurboStreamFromFollowsTheHubProtocol() {
    let hub = hub_of(&service(CLASS, "mercure.hub.default")).expect("a HubInterface");
    let expected = if TopicResolver::speaks_protocol_v1(Some(&hub)) {
        "<turbo-mercure-stream-source src=\"http://127.0.0.1:3000/.well-known/mercure?match_urlpattern=https%3A%2F%2Fsymfony.com%2Fux-turbo%2FSymfony%255CUX%255CTurbo%255CTests%255CFixtures%255CBook%2F%3Aid\"></turbo-mercure-stream-source>"
    } else {
        "<turbo-mercure-stream-source src=\"http://127.0.0.1:3000/.well-known/mercure?topic=https%3A%2F%2Fsymfony.com%2Fux-turbo%2FSymfony%255CUX%255CTurbo%255CTests%255CFixtures%255CBook%2F%7Bid%7D\"></turbo-mercure-stream-source>"
    };
    let case = case(
        "MercureStreamSourceRendererTest::testRenderTurboStreamFromFollowsTheHubProtocol",
        0,
    );
    assert_eq!(
        Ok(expected.to_owned()),
        render(CLASS, &case.template, case.context)
    );
}

/// PHP threw the exception of the case, with `message` in it, and the
/// kernel here throws the same one.
fn assert_rejected(case: Case, message: &str) {
    let (class, text) = case.rendered.expect_err("PHP threw");
    assert_eq!("Twig\\Error\\RuntimeError", class);
    assert!(text.contains(message), "{text}");
    let (actual_class, actual_text) =
        render(CLASS, &case.template, case.context).expect_err("an exception");
    assert_eq!(class, actual_class);
    assert!(actual_text.contains(message), "{actual_text}");
}

#[rstest]
#[case::src(0)]
#[case::src_in_the_component(1)]
#[case::private(2)]
#[case::list(3)]
fn testRenderTurboStreamFromRejectsInvalidAttributes(#[case] index: usize) {
    let case = case(
        "MercureStreamSourceRendererTest::provideInvalidAttributes",
        index,
    );
    let message = case.expected.clone().expect("expected");
    assert_rejected(case, &message);
}

/// `Request::create($uri)`, as the current request.
fn request(uri: &str) -> RequestHandle {
    RequestHandle::new(Request::create(uri).expect("a request"))
}

/// `renderWithAuthorizationCookie($template, $context, $hub)`: the HTML,
/// and the claims of the cookie of `hub`.
fn render_with_authorization_cookie(case: Case, hub: &str) -> (String, Json) {
    let request = request("http://127.0.0.1/");
    let html = render_in(CLASS, &case.template, case.context, Some(&request)).expect("rendered");

    let cookies = request.with(|request| request.attributes().get(COOKIES_ATTRIBUTE, Value::Null));
    let cookie = cookies
        .as_array()
        .and_then(|cookies| cookies.get(&Key::from(hub)))
        .and_then(CookieObject::cookie)
        .expect("a cookie");
    let token = cookie.value().expect("a value").to_string();
    let claims = token.split('.').nth(1).expect("claims");
    let claims = URL_SAFE_NO_PAD.decode(claims).expect("base64");
    (html, serde_json::from_slice(&claims).expect("JSON"))
}

#[rstest]
#[case::private(0, json!(["chat"]))]
#[case::subscribe(1, json!(["chat", "news"]))]
#[case::subscribe_to_a_single_topic(2, json!(["chat", "news"]))]
#[case::subscribe_to_no_topic(3, json!(["chat"]))]
#[case::subscribe_to_entities(4, json!([
    "chat",
    "https://symfony.com/ux-turbo/Symfony%5CUX%5CTurbo%5CTests%5CFixtures%5CBook/{id}",
    "https://symfony.com/ux-turbo/Symfony%5CUX%5CTurbo%5CTests%5CFixtures%5CBook/123",
]))]
#[case::component(5, json!(["chat", "news"]))]
fn testRenderTurboStreamFromGrantsTheSubscribedTopics(
    #[case] index: usize,
    #[case] expected_grants: Json,
) {
    let case = case(
        "MercureStreamSourceRendererTest::provideSubscribeTestCases",
        index,
    );
    let expected = case.expected.clone().expect("expected");
    let (html, claims) = render_with_authorization_cookie(case, "legacy");

    assert_eq!(expected, html);
    assert_eq!(expected_grants, claims["mercure"]["subscribe"]);
}

#[rstest]
#[case::subscribe(0, json!([{"match": "chat"}, {"match": "news"}]))]
#[case::subscribe_to_a_class_name(1, json!([
    {"match": "chat"},
    {
        "match": "https://symfony.com/ux-turbo/Symfony%5CUX%5CTurbo%5CTests%5CFixtures%5CBook/:id",
        "match_type": "urlpattern",
    },
]))]
fn testRenderTurboStreamFromGrantsTheSubscribedTopicsWithProtocolV1(
    #[case] index: usize,
    #[case] expected_grants: Json,
) {
    let case = case(
        "MercureStreamSourceRendererTest::provideSubscribeWithProtocolV1TestCases",
        index,
    );
    let (html, claims) = render_with_authorization_cookie(case, "v1");

    assert_eq!(
        "<turbo-mercure-stream-source src=\"http://127.0.0.1:3000/.well-known/mercure?match=chat\" private></turbo-mercure-stream-source>",
        html
    );
    assert_eq!(
        expected_grants,
        claims["authorization_details"][0]["topics"]
    );
}

#[test]
fn testRenderTurboStreamFromRejectsSubscribeWithoutPrivate() {
    let case = case(
        "MercureStreamSourceRendererTest::testRenderTurboStreamFromRejectsSubscribeWithoutPrivate",
        0,
    );
    assert_rejected(
        case,
        "The \"subscribe\" option of turbo_stream_from() needs the \"private\" option.",
    );
}

/// `createRenderer($hubName, $ignoreCookieDomainErrors, $logger)`, and
/// its `render('chat', $options)` while `uri` is the current request.
fn render_chat(
    hub_name: &str,
    ignore_cookie_domain_errors: bool,
    logger: Option<Arc<dyn LoggerInterface>>,
    options: &PhpArray,
    uri: Option<&str>,
) -> Result<String, Error> {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let get = |id: &str| {
        test.with_test_container(|container| container.get(id, InvalidBehavior::Exception))
            .expect("container")
            .expect("the service")
    };
    let twig = EnvironmentObject::of(&get("twig"))
        .expect("a Twig environment")
        .environment()
        .expect("the environment");
    let renderer = MercureStreamSourceRenderer::new(
        IdAccessor::new(None),
        Rc::clone(&twig),
        hub_name.to_owned(),
        None,
        ignore_cookie_domain_errors,
        logger,
    );
    if let Some(uri) = uri {
        RequestStackObject::stack(&get("request_stack"))
            .expect("a RequestStack")
            .push(request(uri));
    }
    let html = renderer.render(&Value::from("chat"), options);
    test.tear_down().expect("tearDown()");
    html
}

/// `new BufferingLogger()`, as the optional logger argument.
#[expect(clippy::unnecessary_wraps, reason = "the logger argument is optional")]
fn buffering_logger() -> Option<Arc<dyn LoggerInterface>> {
    Some(Arc::new(BufferingLogger::new()))
}

/// Whether the class is a mercure exception (`ExceptionInterface`).
fn is_mercure_exception(error: &Error) -> bool {
    error
        .class()
        .starts_with("Symfony\\Component\\Mercure\\Exception\\")
}

const COOKIE_DOMAIN_ERROR: &str = "Unable to create authorization cookie for a hub on the different second-level domain \"127.0.0.1\".";

#[test]
fn testRenderTurboStreamFromFailsWhenTheAuthorizationCookieCannotBeCreated() {
    let error = render_chat(
        "legacy",
        false,
        None,
        &php_array!["private" => true],
        Some("http://localhost/"),
    )
    .unwrap_err();

    assert!(is_mercure_exception(&error), "{error:?}");
    assert_eq!(COOKIE_DOMAIN_ERROR, error.message());
}

#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "the placeholders of a PSR-3 message"
)]
fn testRenderTurboStreamFromIgnoresCookieDomainErrors() {
    let logger = Arc::new(BufferingLogger::new());
    let html = render_chat(
        "legacy",
        true,
        Some(logger.clone()),
        &php_array!["private" => true],
        Some("http://localhost/"),
    );

    assert_eq!(Ok(String::new()), html);
    let logs = logger.clean_logs();
    assert_eq!(1, logs.len());
    let (level, message, context) = &logs[0];
    assert_eq!(LogLevel::Warning, *level);
    assert_eq!(
        "The private Turbo stream source of the \"{hub}\" Mercure hub is not rendered, as its authorization cookie cannot be created for the domain of the page: {message}",
        message
    );
    assert_eq!(("hub".to_owned(), ContextValue::from("legacy")), context[0]);
    assert_eq!(
        (
            "message".to_owned(),
            ContextValue::from(COOKIE_DOMAIN_ERROR)
        ),
        context[1]
    );
    assert!(matches!(
        &context[2],
        (name, ContextValue::Exception(e))
            if name == "exception" && e.is::<MercureError>()
    ));
}

#[test]
fn testRenderTurboStreamFromDoesNotIgnoreErrorsOfPublicStreamSources() {
    let error =
        render_chat("unknown", true, buffering_logger(), &PhpArray::new(), None).unwrap_err();

    assert!(is_mercure_exception(&error), "{error:?}");
}

#[test]
fn testRenderTurboStreamFromDoesNotIgnoreErrorsBuildingTheUrl() {
    let error = render_chat(
        "unknown",
        true,
        buffering_logger(),
        &php_array!["private" => true],
        Some("http://localhost/"),
    )
    .unwrap_err();

    assert!(is_mercure_exception(&error), "{error:?}");
}

#[test]
fn testRenderTurboStreamFromMergesTheGrantsOfSeveralPrivateStreamSources() {
    let case = case(
        "MercureStreamSourceRendererTest::testRenderTurboStreamFromMergesTheGrantsOfSeveralPrivateStreamSources",
        0,
    );
    let (html, claims) = render_with_authorization_cookie(case, "legacy");

    assert_eq!(
        "<turbo-mercure-stream-source src=\"http://127.0.0.1:3000/.well-known/mercure?topic=chat\" private></turbo-mercure-stream-source>\
         <turbo-mercure-stream-source src=\"http://127.0.0.1:3000/.well-known/mercure?topic=news\" private></turbo-mercure-stream-source>",
        html
    );
    assert_eq!(json!(["chat", "news"]), claims["mercure"]["subscribe"]);
}

#[test]
fn testRenderTurboStreamFromDoesNotIgnoreAHubWithoutTokenFactory() {
    let error = render_chat(
        "default",
        true,
        buffering_logger(),
        &php_array!["private" => true],
        Some("http://localhost/"),
    )
    .unwrap_err();

    assert!(is_mercure_exception(&error), "{error:?}");
    assert!(
        error.message().contains("does not contain a token factory"),
        "{error:?}"
    );
}
