//! Port of `Symfony\UX\Native\Tests\Navigation\NativeNavigatorTest`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native tests/Navigation/NativeNavigatorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the loader takes a shared locator (Arc), as PHP shares objects"
)]

use std::fs;
use std::sync::Arc;

use php_value::{Handle, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::file_locator::FileLocator;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_routing::loader::php_file_loader::PhpFileLoader;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::url_generator::{ReferenceType, UrlGenerator, UrlGeneratorInterface as _};
use symfony_ux_native::config::routes_php;
use symfony_ux_native::error::Error;
use symfony_ux_native::event_listener::native_listener::NATIVE_ATTRIBUTE;
use symfony_ux_native::navigation::HistoricalLocation::{self, Recede, Refresh, Resume};
use symfony_ux_native::navigation::NativeNavigator;

/// `Request::create('https://example.com/notes/new', 'POST')` with the
/// attribute `NativeListener` sets.
fn create_request(native: bool) -> Request {
    let mut request = Request::create_with(
        "https://example.com/notes/new",
        Create {
            method: Some("POST".into()),
            ..Create::default()
        },
    )
    .unwrap();
    request
        .attributes_mut()
        .set(NATIVE_ATTRIBUTE, Value::Bool(native));
    request
}

/// `createNativeRequest()`.
fn create_native_request() -> Request {
    create_request(true)
}

/// `createBrowserRequest()`.
fn create_browser_request() -> Request {
    create_request(false)
}

/// `createNavigator($request)`.
fn create_navigator(request: Option<Request>) -> NativeNavigator {
    let request_stack = RequestStack::new([]);
    if let Some(request) = request {
        request_stack.push(Handle::new(request));
    }

    let config = tempfile::tempdir().unwrap();
    let file = config.path().join("routes.php");
    fs::write(&file, "<?php // ported in crates/ux-native\n").unwrap();
    let loader = PhpFileLoader::new(
        Arc::new(FileLocator::new([config.path().to_string_lossy().as_ref()])),
        None,
    );
    loader.register(&file.to_string_lossy(), routes_php());
    let mut routes = loader
        .load_collection(&Value::from("routes.php"))
        .unwrap()
        .lock()
        .clone();
    routes.add("app_notes", Route::new("/notes").unwrap(), 0);
    routes.add("app_note", Route::new("/notes/{id}").unwrap(), 0);
    let generator = UrlGenerator::new(routes, RequestContext::default(), None, None);

    NativeNavigator::new(
        request_stack,
        Box::new(move |name, parameters| {
            generator
                .generate(name.as_bytes(), parameters, ReferenceType::AbsolutePath)
                .map(|url| url.to_string_lossy().into_owned())
                .map_err(|e| Error::new(e.class().name(), String::from_utf8_lossy(e.message())))
        }),
    )
}

#[track_caller]
fn assert_redirect(expected_url: &str, response: &RedirectResponse) {
    assert_eq!(
        response.get_target_url().to_string_lossy(),
        expected_url,
        "target URL"
    );
    assert_eq!(response.get_status_code(), 303);
}

#[test]
fn testIsNative() {
    assert!(create_navigator(Some(create_native_request())).is_native());
    assert!(!create_navigator(Some(create_browser_request())).is_native());
    assert!(!create_navigator(None).is_native());
}

#[rstest]
#[case::recede(Recede, "/recede_historical_location")]
#[case::refresh(Refresh, "/refresh_historical_location")]
#[case::resume(Resume, "/resume_historical_location")]
fn testRedirectOrGoesToTheHistoricalLocationInANativeApp(
    #[case] location: HistoricalLocation,
    #[case] path: &str,
) {
    let navigator = create_navigator(Some(create_native_request()));

    assert_redirect(path, &navigator.redirect_or(location, "/notes").unwrap());
    assert_redirect(
        path,
        &navigator
            .redirect_or_to_route(location, "app_notes", PhpArray::new())
            .unwrap(),
    );
    assert_redirect(
        path,
        &navigator.redirect_or_back_or(location, "/notes").unwrap(),
    );
    assert_redirect(path, &navigator.redirect(location).unwrap());
}

#[test]
fn testRedirectOrGoesToTheTargetInABrowser() {
    let mut request = create_browser_request();
    request
        .headers_mut()
        .set(b"Referer", "https://example.com/notes/1", true)
        .unwrap();
    let navigator = create_navigator(Some(request));

    assert_redirect("/notes", &navigator.redirect_or(Refresh, "/notes").unwrap());
    assert_redirect(
        "/notes/2",
        &navigator
            .redirect_or_to_route(Refresh, "app_note", php_array!["id" => 2])
            .unwrap(),
    );
    assert_redirect(
        "https://example.com/notes/1",
        &navigator.redirect_or_back_or(Refresh, "/notes").unwrap(),
    );
}

#[rstest]
#[case::no_referer(None)]
#[case::another_host(Some("https://evil.example/notes"))]
#[case::a_host_ending_like_ours(Some("https://example.com.evil.example/notes"))]
#[case::user_info_before_another_host(Some("https://example.com@evil.example/notes"))]
#[case::another_host_before_a_backslash(Some("https://evil.example\\@example.com/notes"))]
#[case::another_scheme(Some("http://example.com/notes"))]
#[case::another_port(Some("https://example.com:8443/notes"))]
#[case::scheme_relative(Some("//evil.example/notes"))]
#[case::relative(Some("/notes/1"))]
fn testRedirectOrBackOrIgnoresARefererFromAnotherOrigin(#[case] referer: Option<&str>) {
    let mut request = create_browser_request();
    if let Some(referer) = referer {
        request
            .headers_mut()
            .set(b"Referer", referer, true)
            .unwrap();
    }

    assert_redirect(
        "/notes",
        &create_navigator(Some(request))
            .redirect_or_back_or(Refresh, "/notes")
            .unwrap(),
    );
}

#[test]
fn testRedirectThrowsInABrowser() {
    let error = create_navigator(Some(create_browser_request()))
        .redirect(Refresh)
        .unwrap_err();

    assert_eq!(error.class, "LogicException");
    assert!(error.message.starts_with("Cannot redirect to the \"refresh\" historical location: the current request does not come from a Hotwire Native app."), "{}", error.message);
}

#[test]
fn testRedirectThrowsWithoutRequest() {
    let error = create_navigator(None).redirect(Recede).unwrap_err();

    assert_eq!(error.class, "LogicException");
}
