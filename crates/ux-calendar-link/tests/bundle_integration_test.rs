//! Port of tests/Integration/BundleIntegrationTest.php.
//!
//! Upstream: symfony/ux-calendar-link tests/Integration/BundleIntegrationTest.php

#![expect(
    clippy::disallowed_types,
    reason = "a clock is shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpString, Thrown, Value};
use symfony_clock::{MockClock, SharedClock};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_ux_calendar_link::calendar_event::EventOptions;
use symfony_ux_calendar_link::dependency_injection::service_objects::{
    IcsBuilderObject, RegistryObject, clock_value,
};
use symfony_ux_calendar_link::provider::calendar_link_provider_interface::INTERFACE;
use symfony_ux_calendar_link::registry::calendar_link_provider_registry::CLASS as REGISTRY;

use crate::test_kernel::{TestCase, kernel_test_case, one_at_a_time};
use crate::{date, event};

const CLASS: &str = "Symfony\\UX\\CalendarLink\\Tests\\Integration\\BundleIntegrationTest";

/// `self::getContainer()->get($id)`.
fn get(test: &TestCase, id: &str) -> Value {
    test.with_test_container(|container| container.get(id, InvalidBehavior::Exception))
        .unwrap()
        .expect(id)
}

/// The demo event of the tests, as a PHP value.
fn demo() -> Value {
    Value::from(event(
        "Demo",
        &date("2026-05-14 09:00", "UTC"),
        &date("2026-05-14 10:00", "UTC"),
        EventOptions::default(),
    ))
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(object) = object else {
        panic!("{method}() on {}", object.debug_type());
    };
    object.call_method(method, arguments).expect("method")
}

/// `self::getContainer()->get('twig')->createTemplate($source)->render(['event' => $event])`.
fn render(source: &str) -> String {
    let test = kernel_test_case(CLASS);
    let twig = get(&test, "twig");
    let template = call(&twig, "createTemplate", &[Value::from(source)]).unwrap();
    let mut context = php_value::PhpArray::new();
    context.insert(php_value::Key::from("event"), demo());
    let output = call(&template, "render", &[Value::Array(context)]).unwrap();
    test.tear_down().unwrap();
    output
        .to_php_string()
        .map_or_default(|s: PhpString| s.to_string_lossy().into_owned())
}

#[test]
fn testContainerCompilesAndRegistersAllProviders() {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);

    let registry = get(&test, REGISTRY);
    let registry = registry
        .as_object()
        .and_then(|o| o.downcast_ref::<RegistryObject>())
        .expect("a CalendarLinkProviderRegistry")
        .registry()
        .unwrap();

    let names: Vec<&str> = registry
        .all()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(vec!["google", "outlook", "office365", "ics"], names);

    // `assertInstanceOf(CalendarLinkProviderInterface::class, $provider)`:
    // the registry holds the `ux_calendar_link.provider` services, whose
    // objects implement the interface.
    for (name, _) in registry.all() {
        let provider = get(&test, &format!("ux_calendar_link.provider.{name}"));
        assert!(
            provider
                .as_object()
                .expect("an object")
                .instance_of(INTERFACE)
        );
    }
    test.tear_down().unwrap();
}

#[test]
fn testDtstampUsesTheContainerClock() {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let clock: SharedClock =
        Arc::new(MockClock::new(date("2026-05-14 08:30:00", "UTC"), None).unwrap());
    test.with_test_container(|container| container.set("clock", clock_value(clock)))
        .unwrap();

    let builder = get(&test, "ux_calendar_link.ics.builder");
    let builder = builder
        .as_object()
        .and_then(|o| o.downcast_ref::<IcsBuilderObject>())
        .expect("an IcsBuilder");
    let ics = builder
        .0
        .build(&event(
            "Demo",
            &date("2026-05-14 09:00", "UTC"),
            &date("2026-05-14 10:00", "UTC"),
            EventOptions::default(),
        ))
        .unwrap();

    assert!(ics.contains("DTSTAMP:20260514T083000Z\r\n"));
    test.tear_down().unwrap();
}

#[test]
fn testTwigRendersCalendarLink() {
    let _one = one_at_a_time();
    let rendered = render("{{- ux_calendar_link(event, 'google').url }}");

    assert!(rendered.starts_with("https://calendar.google.com/calendar/render?"));
    assert!(rendered.contains("text=Demo"));
}

#[test]
fn testTwigRendersAllCalendarLinks() {
    let _one = one_at_a_time();
    let rendered = render("{{- ux_calendar_links(event)|keys|join(',') }}");

    assert_eq!("google,outlook,office365,ics", rendered);
}
