//! tests/Functional/Controller/BatchActionControllerTest.php: `_batch`
//! live requests, each action a sub-request on the mounted component.
//!
//! Upstream: symfony/ux-live-component tests/Functional/Controller/BatchActionControllerTest.php

use php_value::json::decode_assoc;
use php_value::{PhpArray, Value, php_array};
use symfony_ux_live_component::controller::batch_action_controller::BatchActionController;

use crate::browser::Browser;
use crate::live_component_subscriber_functional_test::rawurldecode;

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Functional\\Controller\\BatchActionControllerTest";

/// `$this->dehydrateComponent($this->mountComponent($name))->getProps()`
/// in a new browser.
fn dehydrated(name: &str) -> (Browser, PhpArray) {
    let browser = Browser::new(CLASS);
    let props = browser.dehydrate_component(&browser.mount_component(name, PhpArray::new()));
    (browser, props)
}

/// `['name' => $name, 'args' => ['what' => $what]]`.
fn add(what: &str) -> Value {
    Value::Array(php_array! { "name" => "add", "args" => php_array! { "what" => what } })
}

/// `['name' => $name]`.
fn action(name: &str) -> Value {
    Value::Array(php_array! { "name" => name })
}

/// `['props' => $props, 'actions' => $actions]`.
fn batch(props: PhpArray, actions: Vec<Value>) -> PhpArray {
    let mut list = PhpArray::new();
    for action in actions {
        // a list always has its next index free
        let _ = list.push(action);
    }
    php_array! { "props" => props, "actions" => list }
}

/// The first `->post('/_components/with_actions', ...)` of most tests,
/// then the live props of its `ul`.
fn with_actions_rendered(throw: bool) -> (Browser, PhpArray) {
    let (browser, props) = dehydrated("with_actions");
    if throw {
        browser.throw_exceptions();
    }
    browser
        .post_props("/_components/with_actions", &props)
        .assert_successful();
    let live_props = browser.live_props("ul");
    (browser, live_props)
}

#[test]
fn testCanBatchActions() {
    let (browser, props) = dehydrated("with_actions");

    browser
        .throw_exceptions()
        .post_props("/_components/with_actions", &props)
        .assert_successful()
        .assert_see("initial");
    let live_props = browser.live_props("ul");
    browser
        .post_data(
            "/_components/with_actions/add",
            &live_props,
            Some(&php_array! { "what" => "first" }),
        )
        .assert_see("initial")
        .assert_see("first");
    let live_props = browser.live_props("ul");
    browser
        .post_json(
            "/_components/with_actions/_batch",
            &batch(live_props, vec![add("second"), add("third"), add("fourth")]),
            PhpArray::new(),
        )
        .assert_see("initial")
        .assert_see("first")
        .assert_see("second")
        .assert_see("third")
        .assert_see("fourth");
}

#[test]
fn testCanBatchActionsWithAlternateRoute() {
    let (browser, props) = dehydrated("alternate_route");

    browser
        .throw_exceptions()
        .post_props("/alt/alternate_route", &props)
        .assert_successful()
        .assert_see("count: 0");
    let live_props = browser.live_props("div");
    browser
        .post_json(
            "/alt/alternate_route/_batch",
            &batch(
                live_props,
                vec![action("increase"), action("increase"), action("increase")],
            ),
            PhpArray::new(),
        )
        .assert_on("/alt/alternate_route/_batch")
        .assert_successful()
        .assert_see("count: 3");
}

#[test]
fn testRedirect() {
    let (browser, live_props) = with_actions_rendered(true);

    browser
        .intercept_redirects()
        .post_json(
            "/_components/with_actions/_batch",
            &batch(
                live_props,
                vec![add("second"), action("redirect"), add("fourth")],
            ),
            PhpArray::new(),
        )
        .assert_redirected_to("/");
}

#[test]
fn testRedirectWithAcceptHeader() {
    let (browser, live_props) = with_actions_rendered(true);

    browser
        .intercept_redirects()
        .post_json(
            "/_components/with_actions/_batch",
            &batch(live_props, vec![action("redirect"), action("exception")]),
            php_array! {
                "HTTP_ACCEPT" => "application/vnd.live-component+html",
                "HTTP_X_REQUESTED_WITH" => "XMLHttpRequest",
            },
        )
        .assert_status(204)
        .assert_header_contains("X-Live-Redirect", "1");
}

#[test]
fn testDownloadDoesNotShortCircuitBatch() {
    // unlike a redirect, a download no longer ends the batch: it rides along with the
    // final render, so the actions queued after it still run
    let (browser, props) = dehydrated("download_file");

    browser
        .throw_exceptions()
        .post_json(
            "/_components/download_file/_batch",
            &batch(props, vec![action("download"), action("noDownload")]),
            PhpArray::new(),
        )
        .assert_status(200)
        .assert_see_in("#count", "2");
    let filename = browser
        .header("X-Live-Download-Filename")
        .expect("X-Live-Download-Filename");
    let body = browser.content_bytes();
    let html_length = browser
        .header("X-Live-Html-Length")
        .and_then(|length| length.parse::<usize>().ok())
        .unwrap_or(0)
        .min(body.len());

    assert_eq!("foo.json", rawurldecode(&filename));
    assert!(
        decode_assoc(&body[html_length..], 512, false)
            .expect("json")
            .identical(&Value::Array(php_array! { "foo" => "bar" }))
    );
}

#[test]
fn testLastDownloadWinsWithinABatch() {
    let (browser, props) = dehydrated("download_file");

    browser
        .throw_exceptions()
        .post_json(
            "/_components/download_file/_batch",
            &batch(props, vec![action("download"), action("downloadEmpty")]),
            PhpArray::new(),
        )
        .assert_status(200);
    let filename = browser
        .header("X-Live-Download-Filename")
        .expect("X-Live-Download-Filename");

    assert_eq!("empty.txt", rawurldecode(&filename));
}

#[test]
fn testException() {
    let (browser, live_props) = with_actions_rendered(false);

    let error = browser.post_json_error(
        "/_components/with_actions/_batch",
        &batch(
            live_props,
            vec![add("second"), action("exception"), add("fourth")],
        ),
    );

    assert_eq!("RuntimeException", error.class());
    assert!(error.message().contains("Exception message"), "{error:?}");
}

#[test]
fn testCannotBatchWithNonLiveAction() {
    let (browser, live_props) = with_actions_rendered(false);

    let error = browser.post_json_error(
        "/_components/with_actions/_batch",
        &batch(
            live_props,
            vec![add("second"), action("nonLive"), add("fourth")],
        ),
    );

    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException",
        error.class()
    );
    assert!(
        error
            .message()
            .contains("The action \"nonLive\" either doesn't exist or is not allowed"),
        "{error:?}"
    );
}

#[test]
fn testAcceptsBatchAtMaxActions() {
    let (browser, live_props) = with_actions_rendered(true);

    let actions = (0..BatchActionController::MAX_ACTIONS_PER_BATCH)
        .map(|i| add(&format!("item-{i}")))
        .collect();
    browser
        .post_json(
            "/_components/with_actions/_batch",
            &batch(live_props, actions),
            PhpArray::new(),
        )
        .assert_successful()
        .assert_see("item-0")
        .assert_see("item-49");
}

#[test]
fn testRejectsBatchAboveMaxActions() {
    let (browser, live_props) = with_actions_rendered(false);

    let actions = vec![add("x"); BatchActionController::MAX_ACTIONS_PER_BATCH + 1];
    let error = browser.post_json_error(
        "/_components/with_actions/_batch",
        &batch(live_props, actions),
    );

    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException",
        error.class()
    );
    assert!(
        error.message().contains("Too many actions in batch."),
        "{error:?}"
    );
}
