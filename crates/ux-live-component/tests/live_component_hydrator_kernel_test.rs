//! The tests of tests/Integration/LiveComponentHydratorTest.php that
//! mount the fixture components of the booted test kernel
//! (`LiveComponentTestHelper`).
//!
//! Upstream: symfony/ux-live-component tests/Integration/LiveComponentHydratorTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::{Key, Object, PhpArray, Value, php_array};

use crate::browser::Browser;

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Integration\\LiveComponentHydratorTest";

/// `$component->$property`.
fn property(component: &Object, property: &str) -> Value {
    component
        .properties()
        .get(&Key::from(property))
        .cloned()
        .unwrap_or_default()
}

/// `assertSame($expected, $actual)` for arrays.
fn assert_same(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(actual.clone())),
        "{expected:?} !== {actual:?}"
    );
}

#[test]
fn testCanDehydrateAndHydrateComponentsWithAttributes() {
    let browser = Browser::new(CLASS);
    let attributes = php_array! { "class" => "foo", "value" => Value::Null };
    let mounted = browser.mount_component_without_live_id("with_attributes", attributes.clone());

    assert_same(&attributes, &mounted.attributes().all());

    let dehydrated_props = browser.dehydrate_component(&mounted);

    let Some(Value::Array(dehydrated_attributes)) = dehydrated_props.get(&Key::from("@attributes"))
    else {
        panic!("Failed asserting that an array has the key '@attributes'.");
    };
    assert_same(&attributes, dehydrated_attributes);

    let actual_attributes = browser.hydrate_component(
        &browser.get_component("with_attributes"),
        &String::from_utf8_lossy(mounted.name()),
        dehydrated_props,
    );

    assert_same(&attributes, &actual_attributes.all());
}

#[test]
fn testCanDehydrateAndHydrateComponentsWithEmptyAttributes() {
    let browser = Browser::new(CLASS);
    let mounted = browser.mount_component_without_live_id("with_attributes", PhpArray::new());

    assert_same(&PhpArray::new(), &mounted.attributes().all());

    let dehydrated_props = browser.dehydrate_component(&mounted);

    assert!(dehydrated_props.get(&Key::from("_attributes")).is_none());

    let actual_attributes = browser.hydrate_component(
        &browser.get_component("with_attributes"),
        &String::from_utf8_lossy(mounted.name()),
        dehydrated_props,
    );

    assert_same(&PhpArray::new(), &actual_attributes.all());
}

#[test]
fn testCorrectlyUsesCustomFrontendNameInDehydrateAndHydrate() {
    let browser = Browser::new(CLASS);
    let mounted = browser.mount_component(
        "component3",
        php_array! { "prop1" => "value1", "prop2" => "value2" },
    );
    let dehydrated_props = browser.dehydrate_component(&mounted);

    assert!(dehydrated_props.get(&Key::from("prop1")).is_none());
    assert!(dehydrated_props.get(&Key::from("prop2")).is_none());
    assert_eq!(
        Some(&Value::from("value1")),
        dehydrated_props.get(&Key::from("myProp1"))
    );
    assert_eq!(
        Some(&Value::from("value2")),
        dehydrated_props.get(&Key::from("myProp2"))
    );

    let component = browser.get_component("component3");

    browser.hydrate_component(
        &component,
        &String::from_utf8_lossy(mounted.name()),
        dehydrated_props,
    );

    assert_eq!(Value::from("value1"), property(&component, "prop1"));
    assert_eq!(Value::from("value2"), property(&component, "prop2"));
}

#[test]
fn testPreDehydrateAndPostHydrateHooksCalled() {
    let browser = Browser::new(CLASS);
    let mounted = browser.mount_component("component2", PhpArray::new());

    let component = mounted.component().clone();

    assert_eq!(
        Value::Bool(false),
        property(&component, "preDehydrateCalled")
    );
    assert_eq!(
        Value::Bool(false),
        property(&component, "postHydrateCalled")
    );

    let dehydrated = browser.dehydrate_component(&mounted);

    assert_eq!(
        Value::Bool(true),
        property(&component, "preDehydrateCalled")
    );
    assert_eq!(
        Value::Bool(false),
        property(&component, "postHydrateCalled")
    );

    let component = browser.get_component("component2");

    assert_eq!(
        Value::Bool(false),
        property(&component, "preDehydrateCalled")
    );
    assert_eq!(
        Value::Bool(false),
        property(&component, "postHydrateCalled")
    );

    browser.hydrate_component(
        &component,
        &String::from_utf8_lossy(mounted.name()),
        dehydrated,
    );

    assert_eq!(
        Value::Bool(false),
        property(&component, "preDehydrateCalled")
    );
    assert_eq!(Value::Bool(true), property(&component, "postHydrateCalled"));
}
