//! tests/Functional/LiveActionNamedLikeMutatorTest.php: live actions with
//! the name of a setter, an adder, a remover or a getter are only called
//! as actions, never to write or read a prop.
//!
//! Upstream: symfony/ux-live-component tests/Functional/LiveActionNamedLikeMutatorTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "the test keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::{Key, PhpArray, Value, php_array};

use crate::browser::Browser;

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\LiveActionNamedLikeMutatorTest";
const NAME: &str = "with_actions_named_like_mutators";

fn data() -> PhpArray {
    php_array! {
        "categories" => php_array!["Spam"],
        "price" => "10",
        "rate" => "5",
        "tags" => php_array!["Eggs"],
        "discount" => "20",
        "cost" => "30",
    }
}

fn no_called_action() -> Value {
    Value::Array(PhpArray::new())
}

#[test]
fn testMountDoesNotCallLiveActions() {
    let browser = Browser::new(CLASS);
    let mounted = browser.mount_component(NAME, data());

    let properties = mounted.component().properties();
    let property = |name: &str| {
        properties
            .get(&Key::from(name))
            .cloned()
            .unwrap_or_default()
    };
    assert_eq!(
        "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\WithActionsNamedLikeMutators",
        mounted.component().class()
    );
    assert!(property("calledActions").identical(&no_called_action()));
    for (name, value) in data().iter() {
        let name = name.to_value().to_php_string().expect("a property name");
        assert!(
            property(&name.to_string_lossy()).identical(value),
            "{name:?}"
        );
    }
}

#[test]
fn testDehydrationDoesNotCallLiveActions() {
    let browser = Browser::new(CLASS);
    let mounted = browser.mount_component(NAME, PhpArray::new());
    let props = browser.dehydrate_component(&mounted);

    let properties = mounted.component().properties();
    let called = properties.get(&Key::from("calledActions"));
    assert_eq!(Some(&no_called_action()), called);
    assert_eq!(Some(&Value::Int(0)), props.get(&Key::from("score")));
}

#[test]
fn testHydrationDoesNotCallLiveActions() {
    let browser = Browser::new(CLASS);
    let props = browser.dehydrate_component(&browser.mount_component(NAME, PhpArray::new()));

    browser
        .throw_exceptions()
        .post_json(
            "/_components/with_actions_named_like_mutators",
            &php_array! { "props" => props, "updated" => data() },
            PhpArray::new(),
        )
        .assert_successful()
        .assert_contains("Called actions: []")
        .assert_contains("Categories: Spam")
        .assert_contains("Price: 10")
        .assert_contains("Rate: 5")
        .assert_contains("Tags: Eggs")
        .assert_contains("Discount: 20")
        .assert_contains("Cost: 30");
}

#[test]
fn testUrlBoundPropsDoNotCallLiveActions() {
    Browser::new(CLASS)
        .throw_exceptions()
        .visit("/render-template/render_with_actions_named_like_mutators?categories[]=Spam&price=10&rate=5&tags[]=Eggs&discount=20")
        .assert_successful()
        .assert_contains("Called actions: []")
        .assert_contains("Categories: Spam")
        .assert_contains("Price: 10")
        .assert_contains("Rate: 5")
        .assert_contains("Tags: Eggs")
        .assert_contains("Discount: 20");
}
