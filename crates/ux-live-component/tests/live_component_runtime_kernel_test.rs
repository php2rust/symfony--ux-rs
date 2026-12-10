//! tests/Integration/Twig/LiveComponentRuntimeTest.php: the runtime of the
//! booted test kernel builds a component URL, and the kernel renders the
//! component from it. `new \DateTime('2022-10-06-0')` is made with
//! `createFromFormat('!Y-m-dP', ...)`: php-date's text parser does not
//! read the `-0` zone; both give 2022-10-06 00:00 at offset +00:00.
//!
//! Upstream: symfony/ux-live-component tests/Integration/Twig/LiveComponentRuntimeTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_date::DateTimeImmutable;
use php_date::object::DateTime;
use php_value::{Value, php_array};
use symfony_twig_bridge::service::RuntimeObject;
use symfony_ux_live_component::twig::live_component_runtime::LiveComponentRuntime;

use crate::browser::Browser;

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Integration\\Twig\\LiveComponentRuntimeTest";

#[test]
fn testGetComponentUrl() {
    let browser = Browser::new(CLASS);
    let service = browser.service("ux.live_component.twig.component_runtime");
    let runtime = RuntimeObject::of(&service)
        .expect("a runtime service")
        .runtime()
        .expect("the runtime");
    let runtime = runtime
        .downcast_ref::<LiveComponentRuntime>()
        .expect("assert($runtime instanceof LiveComponentRuntime)");

    let date = DateTimeImmutable::create_from_format("!Y-m-dP", "2022-10-06-0", None)
        .expect("new \\DateTime('2022-10-06-0')");
    let url = runtime
        .get_component_url(
            b"component1",
            php_array! {
                "prop1" => Value::Null,
                "prop2" => DateTime::object(date),
                "prop3" => "howdy",
                "attributes" => php_array! { "id" => "in-a-real-scenario-it-would-already-have-one" },
            },
        )
        .expect("getComponentUrl()")
        .to_string_lossy()
        .into_owned();

    assert!(
        url.starts_with("/_components/component1?props=%7B%22prop1%22:null,%22prop2%22:%222022-10-06T00:00:00%2B00:00%22,%22prop3%22:%22howdy%22,%22"),
        "{url}"
    );
    browser
        .throw_exceptions()
        .visit(&url)
        .assert_successful()
        .assert_see("Prop2: 2022-10-06 12:00")
        .assert_see("Prop3: howdy");
}
