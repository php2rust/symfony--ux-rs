//! `FieldAutocompleterTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Functional/FieldAutocompleterTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "the browser (one test at a time) lives as long as the test"
)]

use php_value::{Object, PhpArray, Value, php_array};
use serde_json::{Value as Json, json};
use symfony_security_core::user::in_memory_user::InMemoryUser;

use crate::browser::Browser;
use crate::fixtures::factory::{
    category_factory, category_tag_factory, create_many, create_one, ingredient_factory,
    product_factory, product_tag_factory,
};
use crate::fixtures::form::CATEGORY_WITH_DEFAULT_EXTRA_OPTIONS_AUTOCOMPLETE_TYPE;
use crate::functional::{category_autocomplete_url, excluded, id_string, name, query_string};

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

/// `CategoryFactory::createOne(['name' => $name, 'code' => $code])`.
fn category(name: &str, code: &str) -> Object {
    create_one(
        category_factory(),
        php_array! { "name" => name, "code" => code },
    )
}

#[test]
fn testItOnlyReturnsTheChoicesOfTheField() {
    let browser = Browser::new(CLASS);
    category("public category", "public");
    category("private category", "private");

    browser
        .throw_exceptions()
        .get("/test/autocomplete/category_with_choices_autocomplete_type")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["public category"]))
        .get("/test/autocomplete/category_with_choices_autocomplete_type?query=private")
        .assert_successful()
        .assert_json_matches("length(results)", 0);
}

#[test]
fn testItRefusesToServeAFieldWithAChoiceFilter() {
    let browser = Browser::new(CLASS);
    let error = browser
        .throw_exceptions()
        .get_error("/test/autocomplete/category_with_choice_filter_autocomplete_type");

    assert_eq!("LogicException", error.class());
    assert!(
        error.message().contains("The \"choice_filter\" option of the \"Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Form\\CategoryWithChoiceFilterAutocompleteType\" field cannot be applied by the autocomplete endpoint"),
        "{error:?}"
    );
}

#[test]
fn testItKeepsTheExtraOptionsOfTheFieldWhenTheRequestHasNone() {
    let browser = Browser::new(CLASS);
    category("public category", "public");
    category("private category", "private");
    let url = category_autocomplete_url(
        &browser,
        CATEGORY_WITH_DEFAULT_EXTRA_OPTIONS_AUTOCOMPLETE_TYPE,
        php_array! { "code" => "private" },
    );

    browser
        .throw_exceptions()
        .get("/test/autocomplete/category_with_default_extra_options_autocomplete_type")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["public category"]))
        .get(&url)
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["private category"]));
}

#[test]
fn testItListsPreferredChoicesFirst() {
    let browser = Browser::new(CLASS);
    category("foo alpha", "alpha");
    category("foo bravo", "preferred");
    category("bar charlie", "charlie");
    category("bar delta", "preferred");

    browser
        .throw_exceptions()
        .get("/test/autocomplete/category_with_preferred_choices_autocomplete_type")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["foo bravo", "bar delta"]))
        .get("/test/autocomplete/category_with_preferred_choices_autocomplete_type?page=2")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["bar charlie", "foo alpha"]))
        .assert_json_matches("next_page", Json::Null)
        .get("/test/autocomplete/category_with_preferred_choices_autocomplete_type?query=foo")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["foo bravo", "foo alpha"]));
}

#[test]
fn testItListsPreferredChoicesFirstOnceTheExcludedValuesAreRemoved() {
    let browser = Browser::new(CLASS);
    category("foo alpha", "alpha");
    let excluded = excluded(&[id_string(&category("foo bravo", "preferred"))]);
    category("bar charlie", "charlie");
    category("bar delta", "preferred");

    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/category_with_preferred_choices_autocomplete_type?{excluded}"
        ))
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["bar delta", "bar charlie"]))
        .get(&format!(
            "/test/autocomplete/category_with_preferred_choices_autocomplete_type?{excluded}&page=2"
        ))
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["foo alpha"]))
        .assert_json_matches("next_page", Json::Null);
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
fn testItIsOnlyServedByTheRouteOfItsAttribute() {
    let browser = Browser::new(CLASS);
    create_one(ingredient_factory(), php_array! { "name" => "Flour" });
    create_one(category_factory(), php_array! { "name" => "foo" });

    browser
        .get("/alt/test/autocomplete/alternate_route_autocomplete_type")
        .assert_successful()
        .assert_json_matches("length(results)", 1)
        .get("/test/autocomplete/alternate_route_autocomplete_type")
        .assert_status(404)
        .get("/alt/test/autocomplete/category_autocomplete_type")
        .assert_status(404);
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

/// The ids of `$number` new categories.
fn category_ids(number: usize, attributes: PhpArray) -> Vec<String> {
    create_many(category_factory(), number, attributes)
        .iter()
        .map(id_string)
        .collect()
}

#[test]
fn testItExcludesTheGivenValuesBeforePaginating() {
    let browser = Browser::new(CLASS);
    let ids = category_ids(12, PhpArray::new());

    // max_results = 10, 11 results once excluded
    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/category_no_choice_label_autocomplete_type?{}",
            excluded(&ids[..1])
        ))
        .assert_successful()
        .assert_json_matches("results[*].value", json!(ids[1..11]));

    let next_page = browser.json()["next_page"]
        .as_str()
        .expect("a next page")
        .to_owned();

    browser
        .get(&next_page)
        .assert_successful()
        .assert_json_matches("results[*].value", json!([ids[11]]))
        .assert_json_matches("next_page", Json::Null);
}

#[test]
fn testItExcludesTheGivenUuidValuesWithACustomQueryBuilderAlias() {
    let browser = Browser::new(CLASS);
    let ids: Vec<String> = create_many(ingredient_factory(), 3, PhpArray::new())
        .iter()
        .map(id_string)
        .collect();

    let results = browser
        .throw_exceptions()
        // the query builder uses the "o" alias
        .get(&format!(
            "/test/autocomplete/ingredient_autocomplete_type?{}",
            excluded(&ids[..1])
        ))
        .assert_successful()
        .json();

    let mut values: Vec<&str> = results["results"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|result| result["value"].as_str())
        .collect();
    values.sort_unstable();
    let mut expected: Vec<&str> = ids[1..].iter().map(String::as_str).collect();
    expected.sort_unstable();
    assert_eq!(expected, values);
}

#[test]
fn testItExcludesTheGivenValuesWithAFilterQuery() {
    let browser = Browser::new(CLASS);
    let ids = category_ids(12, php_array! { "name" => "foo" });

    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/category_with_filter_query_autocomplete_type?query=foo&{}",
            excluded(&ids[..8])
        ))
        .assert_successful()
        .assert_json_matches("results[*].value", json!(ids[8..]))
        .assert_json_matches("next_page", Json::Null);
}

#[test]
fn testItExcludesTheGivenValuesWithACustomStringValue() {
    let browser = Browser::new(CLASS);
    let codes: Vec<String> = (1..=12).map(|i| format!("code_{i}")).collect();
    for code in &codes {
        create_one(category_factory(), php_array! { "code" => code.as_str() });
    }

    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/category_with_property_name_as_custom_value?{}",
            excluded(&codes[..8])
        ))
        .assert_successful()
        .assert_json_matches("results[*].value", json!(codes[8..]))
        .assert_json_matches("next_page", Json::Null);
}

#[test]
fn testItIgnoresTheExcludedValuesWithACustomCallbackValue() {
    let browser = Browser::new(CLASS);
    create_one(category_factory(), php_array! { "code" => "foo" });
    create_many(category_factory(), 2, PhpArray::new());

    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/category_with_callback_as_custom_value?{}",
            excluded(&["foo"])
        ))
        .assert_successful()
        .assert_json_matches("length(results)", 3);
}

#[test]
fn testItIgnoresInvalidExcludedValues() {
    let browser = Browser::new(CLASS);
    let ids = category_ids(3, PhpArray::new());
    let query = query_string(&php_array! {
        "excluded" => PhpArray::list([
            Value::from(""),
            Value::from("abc"),
            Value::from("1.5"),
            Value::Array(PhpArray::list([Value::from("nested")])),
            Value::from(ids[0].as_str()),
        ]),
    });

    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/category_no_choice_label_autocomplete_type?{query}"
        ))
        .assert_successful()
        .assert_json_matches("results[*].value", json!(ids[1..]))
        .get(&format!(
            "/test/autocomplete/category_no_choice_label_autocomplete_type?excluded={}",
            ids[0]
        ))
        .assert_successful()
        .assert_json_matches("results[*].value", json!(ids));
}

#[test]
fn testItIgnoresTheExcludedValuesBeyondTheLimit() {
    let browser = Browser::new(CLASS);
    let ids = category_ids(3, PhpArray::new());

    // 500 unknown values, then one which is beyond the limit
    let values: Vec<String> = (100_001..=100_500)
        .map(|i| i.to_string())
        .chain([ids[0].clone()])
        .collect();

    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/category_no_choice_label_autocomplete_type?{}",
            excluded(&values)
        ))
        .assert_successful()
        .assert_json_matches("results[*].value", json!(ids));
}

#[test]
fn testItReturnsErrorWhenPageIsTooBig() {
    let browser = Browser::new(CLASS);
    create_one(category_factory(), php_array! { "name" => "foo and baz" });

    browser
        .get("/test/autocomplete/category_autocomplete_type?page=9223372036854775807")
        .assert_status(400);
}
