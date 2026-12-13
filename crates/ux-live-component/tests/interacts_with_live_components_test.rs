//! tests/Functional/Test/InteractsWithLiveComponentsTest.php: live
//! components through `createLiveComponent()` (`TestLiveComponent`) and
//! the event assertions, on the booted test kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/Test/InteractsWithLiveComponentsTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc, as PHPUnit shares the test case"
)]
#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use std::fmt::Debug;
use std::rc::Rc;
use std::sync::MutexGuard;

use foundry::persistence::persistent_object_factory::{Attributes, PersistentObjectFactory};
use php_value::{Key, Object, PhpArray, PhpString, Value, php_array};
use symfony_framework_bundle::test::KernelTestCase;
use symfony_http_foundation::response::Response;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_ux_live_component::test::interacts_with_live_components::{
    Error, InteractsWithLiveComponents,
};
use symfony_ux_live_component::test::test_live_component::TestLiveComponent;

use crate::foundry::{FoundryTest, category_fixture_entity_factory};
use crate::kernel_controllers;
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Functional\\Test\\InteractsWithLiveComponentsTest";

/// The test case, with the test kernel's controllers declared on the
/// thread. Dropping it is the test's `tearDown()`.
#[expect(clippy::struct_field_names, reason = "PHPUnit's test case")]
struct Case {
    /// `Factories` and `ResetDatabase`, for a test that uses the database.
    foundry: Option<FoundryTest>,
    case: Rc<KernelTestCase<Hooks>>,
    _one: MutexGuard<'static, ()>,
}

impl Case {
    fn new() -> Self {
        Self::start(false)
    }

    /// A case whose test uses Foundry's `Factories` and `ResetDatabase`.
    fn with_foundry() -> Self {
        Self::start(true)
    }

    fn start(foundry: bool) -> Self {
        let one = one_at_a_time();
        kernel_controllers::declare();
        let case = Rc::new(kernel_test_case(CLASS));
        let foundry = foundry.then(|| FoundryTest::kernel(CLASS, &case));
        Self {
            foundry,
            case,
            _one: one,
        }
    }

    /// `$this->createLiveComponent($name, $data)`.
    fn create(&self, name: &str, data: PhpArray) -> TestLiveComponent {
        self.case
            .create_live_component(name, data, None)
            .unwrap_or_else(|e| panic!("createLiveComponent({name}): {e:?}"))
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        // Foundry shuts down first (`#[After]`, then `tearDown()`)
        self.foundry.take();
        let _ = self.case.tear_down();
    }
}

/// `(string) $testComponent->render()`.
fn render(component: &mut TestLiveComponent) -> String {
    component.render().expect("render").to_string()
}

/// `$testComponent->component()->$property`.
fn property(component: &mut TestLiveComponent, property: &str) -> Value {
    let object: Object = component.component().expect("component");
    object
        .properties()
        .get(&Key::from(property))
        .cloned()
        .unwrap_or_default()
}

/// `$testComponent->call($action)`.
fn call(component: &mut TestLiveComponent, action: &str) {
    component
        .call(action, PhpArray::new(), PhpArray::new())
        .unwrap_or_else(|e| panic!("call({action}): {e:?}"));
}

/// The message of an assertion that failed.
fn failure<T: Debug>(result: Result<T, Error>) -> String {
    match result {
        Err(Error::AssertionFailed(error)) => error.message().to_owned(),
        other => panic!("expected an AssertionFailedError, got {other:?}"),
    }
}

/// `['%count%' => $count, '%name%' => 'foo']` (or only `%count%`).
fn params(count: i64, name: bool) -> Value {
    let mut params = PhpArray::new();
    params.insert("%count%", Value::Int(count));
    if name {
        params.insert("%name%", Value::from("foo"));
    }
    Value::Array(params)
}

#[test]
fn testCanRenderInitialData() {
    let case = Case::new();
    let mut component = case.create("component2", PhpArray::new());

    assert!(render(&mut component).contains("Count: 1"));
    assert_eq!(Value::Int(1), property(&mut component, "count"));
}

#[test]
fn testCanCreateWithClassString() {
    let case = Case::new();
    let mut component = case.create(
        "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\Component2",
        PhpArray::new(),
    );

    assert!(render(&mut component).contains("Count: 1"));
    assert_eq!(Value::Int(1), property(&mut component, "count"));
}

#[test]
fn testCanCallLiveAction() {
    let case = Case::new();
    let mut component = case.create("component2", PhpArray::new());

    assert!(render(&mut component).contains("Count: 1"));
    assert_eq!(Value::Int(1), property(&mut component, "count"));

    call(&mut component, "increase");

    assert!(render(&mut component).contains("Count: 2"));
    assert_eq!(Value::Int(2), property(&mut component, "count"));
}

#[test]
fn testCanEmitEvent() {
    let case = Case::new();
    let mut component = case.create("component2", PhpArray::new());

    assert!(render(&mut component).contains("Count: 1"));
    assert_eq!(Value::Int(1), property(&mut component, "count"));

    component
        .emit("triggerIncrease", php_array! { "amount" => 2 })
        .expect("emit");

    assert!(render(&mut component).contains("Count: 5"));
    assert_eq!(Value::Int(5), property(&mut component, "count"));
}

#[test]
fn testCanAccessResponse() {
    let case = Case::new();
    let mut component = case.create("component2", PhpArray::new());

    call(&mut component, "redirect");
    let response = component.response().expect("response");

    assert_eq!(302, response.with(Response::get_status_code));
    assert_eq!(
        Some(PhpString::from("1")),
        response.with(|r| r.headers().get("X-Custom-Header", None))
    );
}

#[test]
fn testCannotUpdateComponentIfNoLongerInContext() {
    let case = Case::new();
    let mut component = case.create("component2", PhpArray::new());
    call(&mut component, "redirect");

    let error = component
        .call("increase", PhpArray::new(), PhpArray::new())
        .map(|_| ())
        .expect_err("LogicException");

    assert_eq!("LogicException", error.class);
}

#[test]
fn testCanCallLiveActionWithArguments() {
    let case = Case::new();
    let mut component = case.create("component6", PhpArray::new());

    assert!(render(&mut component).contains("Arg1: not provided"));
    assert!(render(&mut component).contains("Arg2: not provided"));
    assert!(render(&mut component).contains("Arg3: not provided"));
    assert_eq!(Value::Null, property(&mut component, "arg1"));
    assert_eq!(Value::Null, property(&mut component, "arg2"));
    assert_eq!(Value::Null, property(&mut component, "arg3"));

    component
        .call(
            "inject",
            php_array!["arg1" => "hello", "arg2" => 666, "custom" => "33.3"],
            PhpArray::new(),
        )
        .expect("inject");

    assert!(render(&mut component).contains("Arg1: hello"));
    assert!(render(&mut component).contains("Arg2: 666"));
    assert!(render(&mut component).contains("Arg3: 33.3"));
    assert_eq!(Value::from("hello"), property(&mut component, "arg1"));
    assert_eq!(Value::Int(666), property(&mut component, "arg2"));
    assert_eq!(Value::Float(33.3), property(&mut component, "arg3"));
}

#[test]
fn testInvalidEventName() {
    let case = Case::new();
    let mut component = case.create("component2", PhpArray::new());

    let error = component
        .emit("invalid", PhpArray::new())
        .expect_err("an unknown event");

    assert_eq!("InvalidArgumentException", error.class);
}

#[test]
fn testCanSetLiveProp() {
    let case = Case::new();
    let mut component = case.create("component_with_writable_props", PhpArray::new());

    assert!(render(&mut component).contains("Count: 1"));
    assert_eq!(Value::Int(1), property(&mut component, "count"));

    component.set("count", Value::Int(100)).expect("set");

    assert!(render(&mut component).contains("Count: 100"));
    assert_eq!(Value::Int(100), property(&mut component, "count"));
}

#[test]
fn testCanRefreshComponent() {
    let case = Case::new();
    let mut component = case.create("track_renders", PhpArray::new());

    assert!(render(&mut component).contains("Re-Render Count: 1"));

    component.refresh().expect("refresh");

    assert!(render(&mut component).contains("Re-Render Count: 2"));

    component.refresh().expect("refresh");

    assert!(render(&mut component).contains("Re-Render Count: 3"));
}

#[test]
fn testAccessAllLivePropsInsideOnUpdatedHook() {
    let case = Case::new();
    let mut component = case.create(
        "with_on_updated",
        php_array!["number1" => 1, "number2" => 2, "number3" => 3],
    );

    assert!(render(&mut component).contains("Total: 6"));

    component.set("number1", Value::Int(4)).expect("set");

    assert!(render(&mut component).contains("Total: 9"));
}

/// `component_with_emit` after `$action`.
fn with_emit(case: &Case, action: &str) -> TestLiveComponent {
    let mut component = case.create("component_with_emit", PhpArray::new());
    call(&mut component, action);
    component
}

#[test]
fn testAssertComponentEmitEvent() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatEmits");

    case.case
        .assert_component_emit_event(&mut component, "event1")
        .expect("event1")
        .with_data(&php_array!["foo" => "bar", "bar" => "foo"])
        .expect("data");
}

#[test]
fn testAssertComponentEmitEventFails() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatEmits");

    let message = failure(
        case.case
            .assert_component_emit_event(&mut component, "event1")
            .and_then(|event| Ok(event.with_data(&php_array!["foo" => "bar"])?)),
    );

    assert!(message.contains("The event \"event1\" data is different than expected."));
}

#[test]
fn testComponentEmitsExpectedPartialEventData() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatEmits");

    case.case
        .assert_component_emit_event(&mut component, "event1")
        .expect("event1")
        .with_data_subset(&php_array!["foo" => "bar"])
        .and_then(|event| event.with_data_subset(&php_array!["bar" => "foo"]))
        .expect("subsets");
}

#[test]
fn testComponentEmitsExpectedPartialEventDataWithNonScalarValue() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatEmitsWithNonScalarData");
    let mut subset = PhpArray::new();
    subset.insert("params", params(3, true));

    case.case
        .assert_component_emit_event(&mut component, "event1")
        .expect("event1")
        .with_data_subset(&subset)
        .expect("subset");
}

#[test]
fn testComponentEmitsUnexpectedPartialEventDataWithNonScalarValueFails() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatEmitsWithNonScalarData");
    let mut subset = PhpArray::new();
    subset.insert("params", params(4, false));

    let message = failure(
        case.case
            .assert_component_emit_event(&mut component, "event1")
            .and_then(|event| Ok(event.with_data_subset(&subset).map(|_| ())?)),
    );

    assert!(message.contains("The event \"event1\" data \"params\" is different than expected."));
}

#[test]
fn testComponentDoesNotEmitUnexpectedEvent() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatEmits");

    case.case
        .assert_component_not_emit_event(&mut component, "event2")
        .expect("no event2");
}

#[test]
fn testComponentDoesNotEmitUnexpectedEventFails() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatEmits");

    let message = failure(
        case.case
            .assert_component_not_emit_event(&mut component, "event1"),
    );

    assert!(message.contains("The component \"component_with_emit\" did emit event \"event1\"."));
}

#[test]
fn testComponentEmitsEventWithIncorrectDataFails() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatEmits");

    let message = failure(
        case.case
            .assert_component_emit_event(&mut component, "event1")
            .and_then(|event| Ok(event.with_data(&php_array!["foo" => "bar", "foo2" => "bar2"])?)),
    );

    assert!(message.contains("The event \"event1\" data is different than expected."));
}

#[test]
fn testAssertComponentDispatchBrowserEvent() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatDispatchesABrowserEvent");

    case.case
        .assert_component_dispatch_browser_event(&mut component, "browser-event")
        .expect("browser-event")
        .with_payload(&php_array!["fooKey" => "barVal", "barKey" => "fooVal"])
        .expect("payload");
}

#[test]
fn testAssertComponentDispatchBrowserEventFails() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatDispatchesABrowserEvent");

    let message = failure(
        case.case
            .assert_component_dispatch_browser_event(&mut component, "browser-event")
            .and_then(|event| Ok(event.with_payload(&php_array!["fooKey" => "barVal"])?)),
    );

    assert!(message.contains("The event \"browser-event\" payload is different than expected."));
}

#[test]
fn testComponentDispatchesExpectedPartialBrowserEventData() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatDispatchesABrowserEvent");

    case.case
        .assert_component_dispatch_browser_event(&mut component, "browser-event")
        .expect("browser-event")
        .with_payload_subset(&php_array!["fooKey" => "barVal"])
        .and_then(|event| event.with_payload_subset(&php_array!["barKey" => "fooVal"]))
        .expect("subsets");
}

#[test]
fn testComponentDispatchesExpectedPartialBrowserEventDataWithNonScalarValue() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatDispatchesABrowserEventWithNonScalarData");
    let mut subset = PhpArray::new();
    subset.insert("paramsKey", params(3, true));

    case.case
        .assert_component_dispatch_browser_event(&mut component, "browser-event")
        .expect("browser-event")
        .with_payload_subset(&subset)
        .expect("subset");
}

#[test]
fn testComponentDispatchesUnexpectedPartialBrowserEventDataWithNonScalarValueFails() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatDispatchesABrowserEventWithNonScalarData");
    let mut subset = PhpArray::new();
    subset.insert("paramsKey", params(4, false));

    let message = failure(
        case.case
            .assert_component_dispatch_browser_event(&mut component, "browser-event")
            .and_then(|event| Ok(event.with_payload_subset(&subset).map(|_| ())?)),
    );

    assert!(
        message
            .contains("The event \"browser-event\" data \"paramsKey\" is different than expected.")
    );
}

#[test]
fn testComponentDoesNotDispatchUnexpectedBrowserEvent() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatDispatchesABrowserEvent");

    case.case
        .assert_component_not_dispatch_browser_event(&mut component, "browser-event2")
        .expect("no browser-event2");
}

#[test]
fn testComponentDoesNotDispatchUnexpectedBrowserEventFails() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatDispatchesABrowserEvent");

    let message = failure(
        case.case
            .assert_component_not_dispatch_browser_event(&mut component, "browser-event"),
    );

    assert!(message.contains(
        "The component \"component_with_emit\" did dispatch browser event \"browser-event\"."
    ));
}

#[test]
fn testComponentDispatchesBrowserEventWithIncorrectDataFails() {
    let case = Case::new();
    let mut component = with_emit(&case, "actionThatDispatchesABrowserEvent");

    let message =
        failure(
            case.case
                .assert_component_dispatch_browser_event(&mut component, "browser-event")
                .and_then(|event| {
                    Ok(event
                        .with_payload(&php_array!["fooKey" => "barVal", "fooKey2" => "barVal2"])?)
                }),
        );

    assert!(message.contains("The event \"browser-event\" payload is different than expected."));
}

#[test]
fn testSetLocaleRenderLocalizedComponent() {
    let case = Case::new();
    let mut component = case.create("localized_route", PhpArray::new());
    component.set_route_locale("fr");
    assert!(render(&mut component).contains("Locale: fr"));

    component.refresh().expect("refresh");
    assert!(render(&mut component).contains("Locale: fr"));

    component.set_route_locale("es");
    assert!(render(&mut component).contains("Locale: es"));

    let mut component = case.create("localized_route", PhpArray::new());
    component.set_route_locale("de");
    assert!(render(&mut component).contains("Locale: de"));
}

#[test]
fn testActingAs() {
    let case = Case::new();
    let mut component = case.create("with_security", PhpArray::new());
    component
        .acting_as(
            InMemoryUser::new(
                Some("kevin"),
                Some("pass"),
                vec!["ROLE_USER".to_owned()],
                true,
            )
            .expect("user")
            .into_ref(),
            "main",
        )
        .expect("actingAs()");

    assert!(!render(&mut component).contains("Username: kevin"));

    call(&mut component, "setUsername");

    assert!(render(&mut component).contains("Username: kevin"));
}

#[test]
fn testRenderingIsLazy() {
    let case = Case::new();
    let mut component = case.create("with_security", PhpArray::new());

    let error = component.render().expect_err("an AccessDeniedException");
    assert_eq!(
        "Symfony\\Component\\Security\\Core\\Exception\\AccessDeniedException", error.class,
        "{error:?}"
    );
}

#[test]
fn testCanSubmitForm() {
    let case = Case::with_foundry();
    PersistentObjectFactory::create_many(
        category_fixture_entity_factory(),
        5,
        Attributes::default(),
    )
    .expect("createMany()");
    let mut component = case.create("form_with_many_different_fields_type", PhpArray::new());

    let response = component
        .submit_form(
            &php_array! { "form" => Value::Array(php_array! { "text" => "foobar" }) },
            None,
        )
        .expect("submitForm()")
        .response()
        .expect("response()");

    assert_eq!(200, response.with(Response::get_status_code));
    assert!(render(&mut component).contains("foobar"));
}
