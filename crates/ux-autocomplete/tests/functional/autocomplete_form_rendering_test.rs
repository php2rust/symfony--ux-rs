//! `AutocompleteFormRenderingTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Functional/AutocompleteFormRenderingTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "the browser (one test at a time) lives as long as the test"
)]

use php_value::base64::encode as base64_encode;
use php_value::vars::parse_str;
use php_value::{PhpArray, Value, php_array};
use symfony_ux_autocomplete::checksum::checksum_calculator::ChecksumCalculator;

use crate::browser::Browser;
use crate::fixtures::factory::{category_factory, create_one, ingredient_factory};
use crate::fixtures::form::CATEGORY_AUTOCOMPLETE_TYPE;
use crate::functional::{category_autocomplete_url, id_string, query_string};

const CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Functional\\AutocompleteFormRenderingTest";

/// `['product' => $product]`.
fn product_body(product: PhpArray) -> PhpArray {
    php_array! { "product" => Value::Array(product) }
}

/// A list of strings.
fn list(values: &[String]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|v| Value::from(v.as_str())),
    ))
}

#[test]
fn testFieldsRenderWithStimulusController() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test-form")
        .assert_element_attribute_contains(
            "#product_category",
            "data-controller",
            "custom-autocomplete symfony--ux-autocomplete--autocomplete",
        )
        .assert_element_attribute_contains(
            "#product_category",
            "data-symfony--ux-autocomplete--autocomplete-url-value",
            "/test/autocomplete/category_autocomplete_type?extra_options=",
        )
        .assert_element_attribute_contains(
            "#product_category",
            "data-symfony--ux-autocomplete--autocomplete-min-characters-value",
            "2",
        )
        .assert_element_attribute_contains(
            "#product_category",
            "data-symfony--ux-autocomplete--autocomplete-max-results-value",
            "25",
        )
        .assert_element_attribute_contains(
            "#product_category",
            "data-symfony--ux-autocomplete--autocomplete-max-options-value",
            "60",
        )
        .assert_element_attribute_contains(
            "#product_portionSize",
            "data-controller",
            "symfony--ux-autocomplete--autocomplete",
        )
        .assert_element_attribute_contains(
            "#product_tags",
            "data-controller",
            "symfony--ux-autocomplete--autocomplete",
        )
        .assert_element_attribute_contains(
            "#product_tags",
            "data-symfony--ux-autocomplete--autocomplete-tom-select-options-value",
            "createOnBlur",
        )
        .assert_element_attribute_contains(
            "#product_portionSizeResetOnFocus",
            "data-controller",
            "symfony--ux-autocomplete--autocomplete",
        )
        .assert_element_attribute_contains(
            "#product_portionSizeResetOnFocus",
            "data-symfony--ux-autocomplete--autocomplete-reset-on-focus-value",
            "",
        );
}

#[test]
fn testCategoryFieldSubmitsCorrectly() {
    let browser = Browser::new(CLASS);
    let first_cat = create_one(category_factory(), php_array! { "name" => "First cat" });
    create_one(category_factory(), php_array! { "name" => "in space" });
    create_one(category_factory(), php_array! { "name" => "ate pizza" });
    let foo_cat = create_one(
        category_factory(),
        php_array! { "name" => "I contain \"foo\" which CategoryAutocompleteType uses its query_builder option." },
    );

    browser
        .throw_exceptions()
        .get("/test-form")
        // the field renders empty (but the placeholder is there)
        .assert_element_count("#product_category option", 1)
        .assert_not_contains("First cat")
        .post(
            "/test-form",
            product_body(php_array! { "category" => id_string(&first_cat) }),
        )
        // the option does NOT match something returned by query_builder
        // so ONLY the placeholder shows up
        .assert_element_count("#product_category option", 1)
        .assert_not_contains("First cat")
        .post(
            "/test-form",
            product_body(php_array! { "category" => id_string(&foo_cat) }),
        )
        // the one option + placeholder now shows up
        .assert_element_count("#product_category option", 2)
        .assert_contains("which CategoryAutocompleteType uses");
}

#[test]
fn testProperlyLoadsChoicesWithIdValueObjects() {
    let browser = Browser::new(CLASS);
    let ingredient1 = create_one(ingredient_factory(), php_array! { "name" => "Flour" });
    let ingredient2 = create_one(ingredient_factory(), php_array! { "name" => "Sugar" });

    browser
        .throw_exceptions()
        .get("/test-form")
        .assert_element_count("#product_ingredients option", 0)
        .assert_not_contains("Flour")
        .assert_not_contains("Sugar")
        .post(
            "/test-form",
            product_body(php_array! {
                "ingredients" => list(&[id_string(&ingredient1), id_string(&ingredient2)]),
            }),
        )
        // assert that selected options are not lost
        .assert_element_count("#product_ingredients option", 2)
        .assert_contains("Flour")
        .assert_contains("Sugar");
}

#[test]
fn testMultipleDoesNotFailWithoutSelectedChoices() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test-form")
        .assert_element_count("#product_ingredients option", 0)
        .assert_not_contains("Flour")
        .assert_not_contains("Sugar")
        .post(
            "/test-form",
            product_body(php_array! {
                "ingredients" => php_array! { "autocomplete" => PhpArray::new() },
            }),
        )
        .assert_element_count("#product_ingredients option", 0);
}

#[test]
fn testItUsesPassedExtraOptions() {
    let browser = Browser::new(CLASS);
    let ingredient1 = create_one(ingredient_factory(), php_array! { "name" => "Flour" });
    let ingredient2 = create_one(ingredient_factory(), php_array! { "name" => "Sugar" });
    let ingredient3 = create_one(
        ingredient_factory(),
        php_array! { "name" => "Modified Flour" },
    );

    browser
        .throw_exceptions()
        .get("/test-form")
        .assert_element_count("#product_ingredients option", 0)
        .assert_not_contains("Flour")
        .assert_not_contains("Sugar")
        .assert_not_contains("Modified Flour")
        // request all three ingredients
        .post(
            "/test-form",
            product_body(php_array! {
                "ingredients" => list(&[
                    id_string(&ingredient1),
                    id_string(&ingredient2),
                    id_string(&ingredient3),
                ]),
            }),
        )
        // assert that "Modified Flour" is not included
        .assert_element_count("#product_ingredients option", 2)
        .assert_contains("Flour")
        .assert_contains("Sugar")
        .assert_not_contains("Modified Flour");
}

/// `base64_encode(json_encode($data))`.
fn encode_data(json: &str) -> String {
    base64_encode(json.as_bytes())
}

#[test]
fn testItReturnsErrorWhenSendingMalformedExtraOptions() {
    let extra_options_without_checksum = encode_data(r#"{"foo":"bar"}"#);
    let extra_options_with_invalid_checksum = encode_data(r#"{"foo":"bar","@checksum":"invalid"}"#);
    let extra_options_with_valid_checksum =
        encode_data(r#"{"foo":"bar","@checksum":"uS8w5hHFQ+Bzoni7lp6yTr96Z+4F1hal9TLWkyt74bc="}"#);

    Browser::new(CLASS)
        .post(
            &format!(
                "/test/autocomplete/category_autocomplete_type?extra_options={extra_options_without_checksum}"
            ),
            PhpArray::new(),
        )
        .assert_status(400)
        .post(
            &format!(
                "/test/autocomplete/category_autocomplete_type?extra_options={extra_options_with_invalid_checksum}"
            ),
            PhpArray::new(),
        )
        .assert_status(400)
        .post(
            &format!(
                "/test/autocomplete/category_autocomplete_type?extra_options={extra_options_with_valid_checksum}"
            ),
            PhpArray::new(),
        )
        .assert_status(200);
}

#[test]
fn testItReturnsErrorWhenSendingTheExtraOptionsOfAnotherField() {
    let browser = Browser::new(CLASS);
    browser.throw_exceptions().get("/test-form");

    let url = "data-symfony--ux-autocomplete--autocomplete-url-value";
    let category_url = browser.element_attribute("#product_category", url);
    let ingredients_url = browser.element_attribute("#product_ingredients", url);
    let (_, category_query) = category_url.split_once('?').expect("a query");
    let category_query = parse_str(category_query.as_bytes());

    browser
        .get(&category_url)
        .assert_status(200)
        .get(&ingredients_url)
        .assert_status(200);

    browser
        .catch_exceptions()
        .get(&format!(
            "/test/autocomplete/ingredient_autocomplete_type?{}",
            query_string(&php_array! {
                "extra_options" => category_query
                    .get(&"extra_options".into())
                    .cloned()
                    .expect("the extra options"),
            })
        ))
        .assert_status(400);
}

/// `->post('/test/autocomplete/category_autocomplete_type?extra_options='.$extraOptions)
/// ->assertStatus($status)`.
fn post_extra_options(browser: &Browser, extra_options: &str, status: i64) {
    browser
        .post(
            &format!("/test/autocomplete/category_autocomplete_type?extra_options={extra_options}"),
            PhpArray::new(),
        )
        .assert_status(status);
}

#[test]
fn testItReturnsErrorWhenSendingAnIntegerExtraOptionAsAFloat() {
    let checksum = ChecksumCalculator::new("S3CRET")
        .calculate_for_array(
            &php_array! { "foo" => 1 },
            b"/test/autocomplete/category_autocomplete_type",
        )
        .expect("a checksum");

    let browser = Browser::new(CLASS);
    for (foo, status) in [("1", 200), ("1.0", 400)] {
        let extra_options = encode_data(&format!(r#"{{"foo":{foo},"@checksum":"{checksum}"}}"#));
        post_extra_options(&browser, &extra_options, status);
    }
}

#[test]
fn testItAcceptsTheFloatExtraOptionsOfAField() {
    let browser = Browser::new(CLASS);
    let url = category_autocomplete_url(
        &browser,
        CATEGORY_AUTOCOMPLETE_TYPE,
        php_array! { "foo" => 1.0 },
    );

    browser.get(&url).assert_status(200);
}

#[test]
fn testItReturnsErrorWhenExtraOptionsAreNotAnObject() {
    let browser = Browser::new(CLASS);
    let not_base64 = "!!!".to_owned();
    let not_json = encode_data("{not json");
    let json_scalar = encode_data("1");
    let checksum_not_a_string = encode_data(r#"{"@checksum":[]}"#);

    for extra_options in [not_base64, not_json, json_scalar, checksum_not_a_string] {
        post_extra_options(&browser, &extra_options, 400);
    }
}
