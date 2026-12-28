//! tests/Functional/ValidatableComponentTraitTest.php: a component that
//! validates its fields (`ValidatableComponentTrait`) through the test
//! kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/ValidatableComponentTraitTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::{PhpArray, Value, php_array};

use crate::browser::Browser;

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\ValidatableComponentTraitTest";

#[test]
fn testFormValuesRebuildAfterFormChanges() {
    let browser = Browser::new(CLASS);
    let dehydrated_props = browser
        .dehydrate_component(&browser.mount_component("validating_component", PhpArray::new()));

    browser
        .post_props("/_components/validating_component", &dehydrated_props)
        .assert_successful()
        .assert_contains("Has Error: no")
        .assert_contains("Error: \"\"");

    browser
        .post_json(
            "/_components/validating_component",
            &php_array! {
                "props" => Value::Array(dehydrated_props),
                "updated" => Value::Array(php_array! {
                    "name" => "h",
                    "validatedFields" => Value::Array(PhpArray::list([Value::from("name")])),
                }),
            },
            PhpArray::new(),
        )
        .assert_successful()
        .assert_contains("Has Error: yes")
        .assert_contains(
            "Error: \"This value is too short. It should have 3 characters or more.\"",
        );

    let dehydrated_props = browser.live_props("[data-controller=\"live\"]");

    // make a normal POST request with no updates and verify validation still happens
    browser
        .post_props("/_components/validating_component", &dehydrated_props)
        .assert_successful()
        .assert_contains("Has Error: yes");

    browser
        .post_props(
            "/_components/validating_component/resetValidationAction",
            &dehydrated_props,
        )
        .assert_successful()
        .assert_contains("Has Error: no");
}

/// Posts `validatedFields` for a new `validating_component`: 400.
fn validated_fields_are_rejected(fields: impl IntoIterator<Item = Value>) {
    let browser = Browser::new(CLASS);
    let props = browser
        .dehydrate_component(&browser.mount_component("validating_component", PhpArray::new()));

    browser
        .post_json(
            "/_components/validating_component",
            &php_array! {
                "props" => props,
                "updated" => php_array! {
                    "validatedFields" => Value::Array(PhpArray::list(fields)),
                },
            },
            PhpArray::new(),
        )
        .assert_status(400);
}

#[test]
fn testTooManyValidatedFieldsAreRejected() {
    validated_fields_are_rejected((1..=1001).map(|i| Value::from(format!("field{i}"))));
}

#[test]
fn testNonStringValidatedFieldIsRejected() {
    validated_fields_are_rejected([Value::Array(php_array!["name"])]);
}
