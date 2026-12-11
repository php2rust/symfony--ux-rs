//! tests/Functional/Form/ComponentWithFormTest.php: the form components
//! (`ComponentWithFormTrait`, `LiveCollectionTrait`) through the test
//! kernel. The tests that need Doctrine or Foundry stay pending.
//!
//! Upstream: symfony/ux-live-component tests/Functional/Form/ComponentWithFormTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::json::decode_assoc;
use php_value::vectors::phpunit_equals;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::form_view::view_object;

use crate::browser::Browser;

/// `BlogPostFormType::class`.
const BLOG_POST_FORM_TYPE: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Form\\BlogPostFormType";

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Functional\\Form\\ComponentWithFormTest";

/// `['body' => ['data' => json_encode(['props' => $props, 'updated' =>
/// $updated, 'args' => $args])]]`.
fn post(
    browser: &Browser,
    url: &str,
    props: &PhpArray,
    updated: Option<PhpArray>,
    args: Option<PhpArray>,
) {
    let mut data = php_array! { "props" => Value::Array(props.clone()) };
    if let Some(updated) = updated {
        data.insert("updated", Value::Array(updated));
    }
    if let Some(args) = args {
        data.insert("args", Value::Array(args));
    }
    browser.post_json(url, &data, PhpArray::new());
}

/// `json_decode($crawler->filter('[data-controller="live"]')->attr('data-live-props-value'), true)`.
fn live_props(browser: &Browser) -> PhpArray {
    let element = browser
        .crawler()
        .filter("[data-controller=\"live\"]")
        .expect("filter");
    let value = element
        .attr("data-live-props-value", None)
        .expect("attr")
        .expect("data-live-props-value");
    match decode_assoc(value.as_bytes(), 512, false).expect("json_decode") {
        Value::Array(props) => props,
        other => panic!("props: {other:?}"),
    }
}

fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or_default()
}

#[test]
fn testFormValuesRebuildAfterFormChanges() {
    let browser = Browser::new(CLASS);
    browser.visit("/render-template/render_form_with_collection_type");
    let dehydrated_props = live_props(&browser);

    // mimic user typing
    let updated_props = php_array! {
        "blog_post_form.content" => "changed description by user",
        "validatedFields" => list(vec![Value::from("blog_post_form.content")]),
    };

    // post to action, which will add a new embedded comment
    post(
        &browser,
        "/_components/form_with_collection_type/addComment",
        &dehydrated_props,
        Some(updated_props),
        None,
    );
    browser
        .assert_status(422)
        // look for original embedded form
        .assert_contains("<textarea id=\"blog_post_form_comments_0_content\"")
        // look for new embedded form
        .assert_contains("<textarea id=\"blog_post_form_comments_1_content\"")
        // changed text is still present
        .assert_contains("changed description by user</textarea>")
        // check that validation happened and stuck
        .assert_contains("The content field is too short")
        // make sure the title field did not suddenly become validated
        .assert_not_contains("The title field should not be blank");
    let dehydrated_props = live_props(&browser);
    // make sure the 2nd collection type was initialized, that it didn't
    // just "keep" the empty array that we set it to in the component
    let comment = || Value::Array(php_array! { "content" => "" });
    let Value::Array(form) = get(&dehydrated_props, "blog_post_form") else {
        panic!("blog_post_form");
    };
    assert!(phpunit_equals(
        &list(vec![comment(), comment()]),
        &get(&form, "comments")
    ));

    // fake that this field was being validated
    let Value::Array(mut validated_fields) = get(&dehydrated_props, "validatedFields") else {
        panic!("validatedFields");
    };
    validated_fields
        .push(Value::from("blog_post_form.comments.0.content"))
        .expect("push");
    let updated_props = php_array! { "validatedFields" => Value::Array(validated_fields) };

    // post to action, which will remove the original embedded comment
    post(
        &browser,
        "/_components/form_with_collection_type/removeComment",
        &dehydrated_props,
        Some(updated_props),
        Some(php_array! { "index" => "0" }),
    );
    browser
        .assert_status(422)
        // the original embedded form should be gone
        .assert_not_contains("<textarea id=\"blog_post_form_comments_0_content\"")
        // the added one should still be present
        .assert_contains("<textarea id=\"blog_post_form_comments_1_content\"");

    let dehydrated_props = live_props(&browser);
    // the embedded validated field should be gone, since its data is gone
    assert!(phpunit_equals(
        &list(vec![Value::from("blog_post_form.content")]),
        &get(&dehydrated_props, "validatedFields")
    ));

    // empty the collection
    post(
        &browser,
        "/_components/form_with_collection_type/removeComment",
        &dehydrated_props,
        None,
        Some(php_array! { "index" => "1" }),
    );
    browser
        .assert_status(422)
        .assert_not_contains("<textarea id=\"blog_post_form_comments_");
}

#[test]
fn testDataModelAttributeAutomaticallyAdded() {
    let browser = Browser::new(CLASS);
    let dehydrated = browser.dehydrate_component(
        &browser.mount_component("form_with_collection_type", PhpArray::new()),
    );

    post(
        &browser,
        "/_components/form_with_collection_type",
        &dehydrated,
        None,
        None,
    );
    browser.assert_element_attribute_contains("form", "data-model", "on(change)|*");
}

#[test]
fn testFormRemembersValidationFromInitialForm() {
    let browser = Browser::new(CLASS);
    let form_factory = form_factory_of(&browser.service("form.factory")).expect("form.factory");

    let form = form_factory
        .create(BLOG_POST_FORM_TYPE, Value::Null, PhpArray::new())
        .expect("create");
    form.submit(
        Value::Array(php_array! { "title" => "", "content" => "" }),
        true,
    )
    .expect("submit");

    let view = form.create_view(None).expect("createView");
    let mounted = browser.mount_component(
        "form_with_collection_type",
        php_array! { "form" => view_object(&view) },
    );

    // component should recognize that it is already submitted
    let component = mounted.component();
    assert!(
        component
            .property_store()
            .and_then(|store| store.get("isValidated"))
            .is_some_and(|validated| validated.identical(&Value::Bool(true)))
    );

    let dehydrated_props = browser.dehydrate_component(&mounted);
    let Value::Array(mut validated_fields) = get(&dehydrated_props, "validatedFields") else {
        panic!("validatedFields");
    };
    validated_fields
        .push(Value::from("blog_post_form.content"))
        .expect("push");
    let updated_props = php_array! {
        "blog_post_form.content" => "changed description",
        "validatedFields" => Value::Array(validated_fields),
    };

    post(
        &browser,
        "/_components/form_with_collection_type",
        &dehydrated_props,
        Some(updated_props),
        None,
    );
    browser
        // normal validation happened
        .assert_contains("The content field is too short")
        // title is STILL validated as all fields should be validated
        .assert_contains("The title field should not be blank");
}

#[test]
fn testLiveCollectionTypeAddButtonsByDefault() {
    let browser = Browser::new(CLASS);
    let dehydrated = browser.dehydrate_component(
        &browser.mount_component("form_with_live_collection_type", PhpArray::new()),
    );

    post(
        &browser,
        "/_components/form_with_live_collection_type",
        &dehydrated,
        None,
        None,
    );
    browser
        .assert_contains("<button type=\"button\" id=\"blog_post_form_comments_add\"")
        .assert_contains("<button type=\"button\" id=\"blog_post_form_comments_0_delete\"");
}

#[test]
fn testLiveCollectionTypeFieldsAddedAndRemoved() {
    let browser = Browser::new(CLASS);
    let mut dehydrated_props = browser.dehydrate_component(
        &browser.mount_component("form_with_live_collection_type", PhpArray::new()),
    );

    post(
        &browser,
        "/_components/form_with_live_collection_type",
        &dehydrated_props,
        None,
        None,
    );
    // mimic user typing
    let updated_props = php_array! {
        "blog_post_form.content" => "changed description by user",
        "validatedFields" => list(vec![Value::from("blog_post_form.content")]),
    };
    // post to action, which will add a new embedded comment
    post(
        &browser,
        "/_components/form_with_live_collection_type/addCollectionItem",
        &dehydrated_props,
        Some(updated_props),
        Some(php_array! { "name" => "blog_post_form[comments]" }),
    );
    browser
        .assert_status(422)
        // look for original embedded form
        .assert_contains("<textarea id=\"blog_post_form_comments_0_content\"")
        // look for new embedded form
        .assert_contains("<textarea id=\"blog_post_form_comments_1_content\"")
        // changed text is still present
        .assert_contains("changed description by user</textarea>")
        // check that validation happened and stuck
        .assert_contains("The content field is too short")
        // make sure the title field did not suddenly become validated
        .assert_not_contains("The title field should not be blank");

    dehydrated_props = live_props(&browser);
    // make sure the 2nd collection type was initialized, that it didn't
    // just "keep" the empty array that we set it to in the component
    let comment = || Value::Array(php_array! { "content" => "" });
    let Value::Array(form) = get(&dehydrated_props, "blog_post_form") else {
        panic!("blog_post_form");
    };
    assert!(phpunit_equals(
        &list(vec![comment(), comment()]),
        &get(&form, "comments")
    ));

    // fake that this field was being validated
    let Value::Array(mut validated_fields) = get(&dehydrated_props, "validatedFields") else {
        panic!("validatedFields");
    };
    validated_fields
        .push(Value::from("blog_post_form.0.comments.content"))
        .expect("push");
    let updated_props = php_array! { "validatedFields" => Value::Array(validated_fields) };

    // post to action, which will remove the original embedded comment
    post(
        &browser,
        "/_components/form_with_live_collection_type/removeCollectionItem",
        &dehydrated_props,
        Some(updated_props),
        Some(php_array! { "name" => "blog_post_form[comments]", "index" => "0" }),
    );
    browser
        .assert_status(422)
        // the original embedded form should be gone
        .assert_not_contains("<textarea id=\"blog_post_form_comments_0_content\"")
        // the added one should still be present
        .assert_contains("<textarea id=\"blog_post_form_comments_1_content\"");
    let dehydrated_props = live_props(&browser);
    // the embedded validated field should be gone, since its data is gone
    assert!(phpunit_equals(
        &list(vec![Value::from("blog_post_form.content")]),
        &get(&dehydrated_props, "validatedFields")
    ));
}

#[test]
fn testSubmitFormExceptionMessageContainsFieldPathsAndMessages() {
    let browser = Browser::new(CLASS);
    let mounted = browser.mount_component("form_with_collection_type", PhpArray::new());
    let dehydrated_props = browser.dehydrate_component(&mounted);

    let exception = browser.post_json_error(
        "/_components/form_with_collection_type/save",
        &php_array! {
            "props" => Value::Array(dehydrated_props),
            "updated" => Value::Array(php_array! {
                "blog_post_form.title" => "",
                "blog_post_form.content" => "too short",
                "blog_post_form.comments" => list(vec![Value::Array(php_array! { "content" => "" })]),
            }),
        },
    );

    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Exception\\UnprocessableEntityHttpException",
        exception.class()
    );
    let message = exception.message();
    assert!(message.contains("title"), "{message}");
    assert!(message.contains("content"), "{message}");
    assert!(
        message.contains("The title field should not be blank"),
        "{message}"
    );
    assert!(
        message.contains("The content field is too short"),
        "{message}"
    );
    assert!(
        message.contains("blog_post_form.comments.0.content"),
        "{message}"
    );
    assert!(
        message.contains("The comment content field should not be blank"),
        "{message}"
    );
}
