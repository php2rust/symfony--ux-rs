//! tests/Functional/Form/ComponentWithFormTest.php: the form components
//! (`ComponentWithFormTrait`, `LiveCollectionTrait`) through the test
//! kernel.
//!
//! Upstream: symfony/ux-live-component tests/Functional/Form/ComponentWithFormTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a browser keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use foundry::factory::{Attributes, Factory};
use foundry::persistence::functions::{persist, refresh};
use php_value::json::decode_assoc;
use php_value::vectors::phpunit_equals;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::form_view::view_object;

use crate::browser::Browser;
use crate::foundry::category_fixture_entity_factory;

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

/// `CategoryFixtureEntityFactory::createMany(5)`: the id of the first.
fn create_categories() -> Value {
    let categories =
        Factory::create_many(category_fixture_entity_factory(), 5, Attributes::default())
            .expect("createMany()");
    categories[0]
        .as_object()
        .expect("an entity")
        .call_method("getId", &[])
        .expect("getId()")
        .expect("getId()")
}

fn strings(values: &[&str]) -> Value {
    list(values.iter().map(|&v| Value::from(v)).collect())
}

#[test]
fn testHandleCheckboxChanges() {
    let browser = Browser::with_foundry(CLASS);
    let id = create_categories();

    let mounted = browser.mount_component(
        "form_with_many_different_fields_type",
        php_array! {
            "initialData" => Value::Array(php_array! {
                "choice_multiple" => list(vec![Value::Int(2)]),
                "select_multiple" => list(vec![Value::Int(2)]),
                "checkbox_checked" => true,
            }),
        },
    );

    let dehydrated_props = browser.dehydrate_component(&mounted);
    let expected = Value::Array(php_array! {
        "text" => "",
        "textarea" => "",
        "range" => "",
        "choice" => "",
        "choice_required_with_placeholder" => "",
        "choice_required_with_empty_placeholder" => "",
        "choice_required_without_placeholder" => "2",
        "choice_required_without_placeholder_and_choice_group" => "ok",
        "choice_required_with_preferred_choices_array" => "foo_value",
        "choice_required_with_preferred_choices_callback" => "1",
        "choice_required_with_empty_preferred_choices" => "ok",
        "choice_expanded" => "",
        "choice_multiple" => strings(&["2"]),
        "choice_multiple_disabled" => list(Vec::new()),
        "choice_expanded_disabled" => "",
        "select_multiple" => strings(&["2"]),
        "entity" => Value::from(id.to_php_string().expect("(string) $id")),
        "checkbox" => Value::Null,
        "checkbox_checked" => "1",
        "checkbox_checked_disabled" => Value::Null,
        "file" => "",
        "hidden" => "",
        "complexType" => Value::Array(php_array! { "sub_field" => "" }),
    });
    let form = get(&dehydrated_props, "form");
    assert!(expected.identical(&form), "{form:?}");

    let url = "/_components/form_with_many_different_fields_type";
    browser.throw_exceptions();
    post(&browser, url, &dehydrated_props, None, None);
    browser
        .assert_successful()
        .assert_contains("<input type=\"checkbox\" id=\"form_choice_multiple_1\" name=\"form[choice_multiple][]\" value=\"2\" checked=\"checked\"")
        .assert_contains("<input type=\"checkbox\" id=\"form_choice_multiple_0\" name=\"form[choice_multiple][]\" value=\"1\"")
        .assert_contains("<input type=\"checkbox\" id=\"form_checkbox\" name=\"form[checkbox]\" required=\"required\" value=\"1\"")
        .assert_contains("<input type=\"checkbox\" id=\"form_checkbox_checked\" name=\"form[checkbox_checked]\" required=\"required\" value=\"1\" checked=\"checked\"");

    // check both multiple fields
    let updated_props = php_array! {
        "form" => Value::Array(php_array! { "choice_multiple" => strings(&["1", "2"]) }),
    };
    post(&browser, url, &dehydrated_props, Some(updated_props), None);
    browser
        .assert_contains("<input type=\"checkbox\" id=\"form_choice_multiple_1\" name=\"form[choice_multiple][]\" value=\"2\" checked=\"checked\"")
        .assert_contains("<input type=\"checkbox\" id=\"form_choice_multiple_0\" name=\"form[choice_multiple][]\" value=\"1\" checked=\"checked\"");
    let dehydrated_props = browser.live_props("div");
    let updated_props = php_array! {
        "form" => Value::Array(php_array! {
            // uncheck multiple, check single checkbox
            "checkbox" => "1",
            "choice_multiple" => list(Vec::new()),
            // uncheck previously checked checkbox
            "checkbox_checked" => Value::Null,
        }),
    };

    post(&browser, url, &dehydrated_props, Some(updated_props), None);
    browser
        .assert_contains("<input type=\"checkbox\" id=\"form_choice_multiple_1\" name=\"form[choice_multiple][]\" value=\"2\"")
        .assert_contains("<input type=\"checkbox\" id=\"form_choice_multiple_0\" name=\"form[choice_multiple][]\" value=\"1\"")
        .assert_contains("<input type=\"checkbox\" id=\"form_checkbox\" name=\"form[checkbox]\" required=\"required\" value=\"1\" checked=\"checked\"")
        .assert_contains("<input type=\"checkbox\" id=\"form_checkbox_checked\" name=\"form[checkbox_checked]\" required=\"required\" value=\"1\"");
    let dehydrated_props = browser.live_props("div");
    let updated_props = php_array! {
        "form" => Value::Array(php_array! {
            // check both multiple fields
            "select_multiple" => strings(&["2", "1"]),
        }),
    };

    post(&browser, url, &dehydrated_props, Some(updated_props), None);
    browser
        .assert_contains("<option value=\"2\" selected=\"selected\">")
        .assert_contains("<option value=\"1\" selected=\"selected\">");
}

#[test]
fn testResetForm() {
    let browser = Browser::with_foundry(CLASS);
    create_categories();
    let mounted = browser.mount_component("form_with_many_different_fields_type", PhpArray::new());

    let dehydrated_props = browser.dehydrate_component(&mounted);

    post(
        &browser,
        "/_components/form_with_many_different_fields_type",
        &dehydrated_props,
        Some(php_array! {
            "form" => Value::Array(php_array! {
                "text" => "foo",
                "textarea" => "longer than 5",
            }),
            "validatedFields" => strings(&["form.text", "form.textarea"]),
        }),
        None,
    );
    browser
        .assert_status(422)
        .assert_contains("textarea is too long");

    let dehydrated_props = live_props(&browser);

    post(
        &browser,
        "/_components/form_with_many_different_fields_type/submitAndResetForm",
        &dehydrated_props,
        Some(php_array! { "form.textarea" => "short" }),
        None,
    );
    browser.assert_status(200).assert_contains(
        "<textarea id=\"form_textarea\" name=\"form[textarea]\" required=\"required\"></textarea>",
    );

    // try resetting without submitting
    post(
        &browser,
        "/_components/form_with_many_different_fields_type/resetFormWithoutSubmitting",
        &dehydrated_props,
        None,
        None,
    );
    browser
        .assert_status(200)
        .assert_not_contains("textarea is too long")
        .assert_contains("<textarea id=\"form_textarea\" name=\"form[textarea]\" required=\"required\"></textarea>");
}

const USER: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\User";

#[test]
fn testFormWithLivePropContainingAnEntityImplementingAnInterface() {
    let mut browser = Browser::with_foundry(CLASS);
    let user = persist(
        USER,
        Attributes::from(php_array! { "username" => "Fabien" }),
    )
    .expect("persist()");
    assert_eq!(USER, user.class());
    assert!(phpunit_equals(
        &Value::Int(1),
        &get(&user.properties(), "id")
    ));
    assert!(phpunit_equals(
        &Value::from("Fabien"),
        &get(&user.properties(), "username")
    ));

    let mounted = browser.mount_component(
        "form_with_user_interface",
        php_array! { "user" => Value::Object(user.clone()) },
    );

    let dehydrated = browser.dehydrate_component(&mounted);

    browser.reboot();
    post(
        &browser,
        "/_components/form_with_user_interface",
        &dehydrated,
        Some(php_array! {
            "user_form.username" => "Nicolas",
            "validatedFields" => strings(&["user_form.username"]),
        }),
        None,
    );
    browser
        .assert_status(200)
        .assert_element_attribute_contains("form", "data-model", "on(change)|*");

    let user = refresh(&user).expect("refresh()");
    assert!(phpunit_equals(
        &Value::Int(1),
        &get(&user.properties(), "id")
    ));
    assert!(phpunit_equals(
        &Value::from("Nicolas"),
        &get(&user.properties(), "username")
    ));
}

/// `ini_get('max_input_vars')`: PHP's default.
const MAX_INPUT_VARS: usize = 1000;

/// A browser and the props of a new `name` component.
fn dehydrated(name: &str) -> (Browser, PhpArray) {
    let browser = Browser::new(CLASS);
    let props = browser.dehydrate_component(&browser.mount_component(name, PhpArray::new()));
    (browser, props)
}

#[test]
fn testLiveCollectionTypeDoesNotReuseTheIndexOfARemovedItem() {
    let (browser, props) = dehydrated("form_with_live_collection_type");

    post(
        &browser,
        "/_components/form_with_live_collection_type/removeCollectionItem",
        &props,
        None,
        Some(php_array! { "name" => "blog_post_form[comments]", "index" => "0" }),
    );
    browser
        .assert_status(200)
        .assert_not_contains("<textarea id=\"blog_post_form_comments_0_content\"");
    let props = live_props(&browser);
    post(
        &browser,
        "/_components/form_with_live_collection_type/addCollectionItem",
        &props,
        None,
        Some(php_array! { "name" => "blog_post_form[comments]" }),
    );
    browser
        .assert_status(200)
        .assert_not_contains("<textarea id=\"blog_post_form_comments_0_content\"")
        .assert_contains("<textarea id=\"blog_post_form_comments_1_content\"");
}

#[test]
fn testFormValuesAreLimitedByMaxInputVars() {
    let (browser, props) = dehydrated("form_with_live_collection_type");

    // "title" and "content" are the two other values of the form
    for (comments, status) in [(MAX_INPUT_VARS - 2, 200), (MAX_INPUT_VARS - 1, 400)] {
        let comment = Value::Array(php_array! { "content" => "Comment" });
        post(
            &browser,
            "/_components/form_with_live_collection_type",
            &props,
            Some(php_array! {
                "blog_post_form" => php_array! {
                    "title" => "Title",
                    "content" => "Content",
                    "comments" => list(vec![comment; comments]),
                },
            }),
            None,
        );
        browser.assert_status(status);
    }
}

#[test]
fn testEmptyCollectionEntriesCountAsFormValues() {
    let (browser, props) = dehydrated("form_with_live_collection_type");

    let empty = list(vec![list(Vec::new()); MAX_INPUT_VARS]);
    post(
        &browser,
        "/_components/form_with_live_collection_type",
        &props,
        Some(php_array! { "blog_post_form.comments" => empty }),
        None,
    );
    browser.assert_status(400);
}

#[test]
fn testTooManyValidatedFieldsAreRejected() {
    let (browser, props) = dehydrated("form_with_collection_type");

    let fields = (1..=1001)
        .map(|i| Value::from(format!("blog_post_form.field{i}")))
        .collect();
    post(
        &browser,
        "/_components/form_with_collection_type",
        &props,
        Some(php_array! { "validatedFields" => list(fields) }),
        None,
    );
    browser.assert_status(400);
}

#[test]
fn testNonStringValidatedFieldIsRejected() {
    let (browser, props) = dehydrated("form_with_collection_type");

    let field = list(vec![Value::from("blog_post_form.content")]);
    post(
        &browser,
        "/_components/form_with_collection_type",
        &props,
        Some(php_array! { "validatedFields" => list(vec![field]) }),
        None,
    );
    browser.assert_status(400);
}
