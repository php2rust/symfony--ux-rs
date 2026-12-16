//! `FieldAutocompleterTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Functional/FieldAutocompleterTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_security_core::user::in_memory_user::InMemoryUser;

use crate::browser::Browser;
use crate::fixtures::factory::{
    category_factory, category_tag_factory, create_many, create_one, product_factory,
    product_tag_factory,
};
use crate::functional::{id_string, name};

const CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Functional\\FieldAutocompleterTest";

#[test]
fn testItReturnsBasicResults() {
    let browser = Browser::new(CLASS);
    let category = create_one(
        category_factory(),
        php_array! { "name" => "foo and baz", "code" => "first" },
    );
    let matching_category = create_one(
        category_factory(),
        php_array! { "name" => "foo and bar", "code" => "second" },
    );

    browser
        .throw_exceptions()
        .get("/test/autocomplete/category_autocomplete_type")
        .assert_successful()
        .assert_json_matches("length(results)", 2)
        .assert_json_matches("results[0].value", id_string(&category))
        .assert_json_matches("results[0].text", "<strong>foo and baz</strong>")
        .get("/test/autocomplete/category_autocomplete_type?query=bar")
        .assert_json_matches("length(results)", 1)
        .assert_json_matches("results[0].value", id_string(&matching_category))
        .get("/test/autocomplete/category_autocomplete_type?query=first")
        .assert_json_matches("length(results)", 1)
        .assert_json_matches("results[0].value", id_string(&category));
}

#[test]
fn testItUsesTheCustomQuery() {
    let browser = Browser::new(CLASS);
    create_one(category_factory(), php_array! { "name" => "foo and bar" });
    create_one(category_factory(), php_array! { "name" => "baz and bar" });

    browser
        .throw_exceptions()
        // query already ONLY returns items matching "foo"
        .get("/test/autocomplete/category_autocomplete_type?query=bar")
        .assert_successful()
        .assert_json_matches("length(results)", 1)
        .assert_json_matches("results[0].text", "<strong>foo and bar</strong>");
}

#[test]
fn testItEnforcesSecurity() {
    let browser = Browser::new(CLASS);
    create_many(
        category_factory(),
        3,
        php_array! { "name" => "foo so that it matches custom query" },
    );

    browser
        // enforce_test_security is a custom flag used in FieldAutocompleterTest
        .get("/test/autocomplete/category_autocomplete_type?enforce_test_security=1")
        .assert_status(401)
        .acting_as(
            InMemoryUser::new(
                Some("mr_autocompleter"),
                None,
                vec!["ROLE_USER".to_owned()],
                true,
            )
            .expect("user")
            .into_ref(),
        )
        .get_with_server(
            "/test/autocomplete/category_autocomplete_type?enforce_test_security=1",
            php_array! {
                "PHP_AUTH_USER" => "mr_autocompleter",
                "PHP_AUTH_PW" => "symfonypass",
            },
        )
        .assert_successful()
        .assert_json_matches("length(results)", 3);
}

#[test]
fn testItCheckMaxResultsOption() {
    let browser = Browser::new(CLASS);
    create_many(category_factory(), 30, php_array! { "name" => "foo" });

    browser
        .throw_exceptions()
        .get("/test/autocomplete/category_autocomplete_type?query=foo")
        .assert_successful()
        .assert_json_matches("length(results)", 25);
}

#[test]
fn testItWorksWithoutAChoiceLabel() {
    let browser = Browser::new(CLASS);
    create_many(category_factory(), 5, php_array! { "name" => "foo" });

    browser
        .throw_exceptions()
        .get("/test/autocomplete/category_no_choice_label_autocomplete_type?query=foo")
        .assert_successful()
        .assert_json_matches("length(results)", 5);
}

#[test]
fn testItUsesTheCustomStringValue() {
    let browser = Browser::new(CLASS);
    let category = create_one(category_factory(), php_array! { "code" => "foo" });

    browser
        .throw_exceptions()
        .get("/test/autocomplete/category_with_property_name_as_custom_value?query=foo")
        .assert_successful()
        .assert_json_matches("results[0].value", "foo")
        .assert_json_matches("results[0].text", name(&category));
}

#[test]
fn testItUsesTheCustomCallbackValue() {
    let browser = Browser::new(CLASS);
    let category = create_one(category_factory(), php_array! { "code" => "foo" });

    browser
        .throw_exceptions()
        .get("/test/autocomplete/category_with_callback_as_custom_value?query=foo")
        .assert_successful()
        .assert_json_matches("results[0].value", "foo")
        .assert_json_matches("results[0].text", name(&category));
}

#[test]
fn testItSearchesByTags() {
    let browser = Browser::new(CLASS);
    let product_tag = create_one(product_tag_factory(), php_array! { "name" => "technology" });
    let category_tag = create_one(
        category_tag_factory(),
        php_array! { "name" => "home appliances" },
    );
    let category = create_one(
        category_factory(),
        php_array! {
            "name" => "Electronics",
            "tags" => Value::Array(PhpArray::list([Value::Object(category_tag)])),
        },
    );
    let product1 = create_one(
        product_factory(),
        php_array! {
            "name" => "Smartphone",
            "tags" => Value::Array(PhpArray::list([Value::Object(product_tag)])),
            "category" => Value::Object(category.clone()),
        },
    );
    let product2 = create_one(
        product_factory(),
        php_array! { "name" => "Laptop", "category" => Value::Object(category) },
    );
    create_one(product_factory(), php_array! { "name" => "Microwave" });

    browser
        .throw_exceptions()
        .get("/test/autocomplete/product_with_tags_autocomplete_type?query=technology")
        .assert_successful()
        .assert_json_matches("length(results)", 1)
        .assert_json_matches("results[0].value", id_string(&product1))
        .assert_json_matches("results[0].text", "<strong>Smartphone</strong>");

    // $this->browser() again: the same browser
    browser
        .get("/test/autocomplete/product_with_tags_autocomplete_type?query=home appliance")
        .assert_successful()
        .assert_json_matches("length(results)", 2)
        .assert_json_matches("results[0].value", id_string(&product1))
        .assert_json_matches("results[1].value", id_string(&product2));
}
