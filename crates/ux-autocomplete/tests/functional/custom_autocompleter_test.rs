//! `CustomAutocompleterTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Functional/CustomAutocompleterTest.php

use php_value::{PhpArray, php_array};
use symfony_security_core::user::in_memory_user::InMemoryUser;

use crate::browser::Browser;
use crate::fixtures::factory::{create_many, create_one, product_factory};
use crate::functional::{excluded, id, id_string};

const CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Functional\\CustomAutocompleterTest";

#[test]
fn testItReturnsBasicResults() {
    let browser = Browser::new(CLASS);
    let product = create_one(product_factory(), php_array! { "name" => "foo" });
    create_one(product_factory(), php_array! { "name" => "bar" });
    create_one(product_factory(), php_array! { "name" => "foo and bar" });

    browser
        .throw_exceptions()
        .get("/test/autocomplete/custom_product")
        .assert_successful()
        .assert_json_matches("length(results)", 3)
        .assert_json_matches("results[0].value", id(&product))
        .assert_json_matches("results[0].text", "foo")
        .get("/test/autocomplete/custom_product?query=bar")
        .assert_json_matches("length(results)", 2);
}

#[test]
fn testItUsesTheCustomQuery() {
    let browser = Browser::new(CLASS);
    create_one(product_factory(), php_array! { "name" => "foo" });
    // ProductFactory::new(['name' => 'foo and bar'])->disable()->create()
    create_one(
        product_factory(),
        php_array! { "name" => "foo and bar", "isEnabled" => false },
    );

    browser
        .throw_exceptions()
        .get("/test/autocomplete/custom_product?query=foo")
        .assert_successful()
        .assert_json_matches("length(results)", 1)
        .assert_json_matches("results[0].text", "foo");
}

#[test]
fn testItOnlySearchedOnSearchableFields() {
    let browser = Browser::new(CLASS);
    create_one(
        product_factory(),
        php_array! { "name" => "foo", "price" => 50 },
    );
    create_one(
        product_factory(),
        php_array! { "name" => "bar", "description" => "foo 50", "price" => 55 },
    );

    browser
        .throw_exceptions()
        // search on name or description
        .get("/test/autocomplete/custom_product?query=foo")
        .assert_successful()
        .assert_json_matches("length(results)", 2)
        .get("/test/autocomplete/custom_product?query=50")
        // price should not be searched
        .assert_json_matches("length(results)", 1)
        .assert_json_matches("results[0].text", "bar");
}

#[test]
fn testItEnforcesSecurity() {
    let browser = Browser::new(CLASS);
    create_many(product_factory(), 3, PhpArray::new());

    browser
        // enforce_test_security is a custom flag used in CustomProductAutocomplete
        .get("/test/autocomplete/custom_product?enforce_test_security=1")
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
            "/test/autocomplete/custom_product?enforce_test_security=1",
            php_array! {
                "PHP_AUTH_USER" => "mr_autocompleter",
                "PHP_AUTH_PW" => "symfonypass",
            },
        )
        .assert_successful()
        .assert_json_matches("length(results)", 3);
}

#[test]
fn testItReturns404OnBadAlias() {
    Browser::new(CLASS)
        .get("/test/autocomplete/not_real")
        .assert_status(404);
}

#[test]
fn testItWorksWithCustomRoute() {
    let browser = Browser::new(CLASS);
    let product = create_one(product_factory(), php_array! { "name" => "foo" });
    create_one(product_factory(), php_array! { "name" => "bar" });
    create_one(product_factory(), php_array! { "name" => "foo and bar" });

    browser
        .throw_exceptions()
        .get("/alt/test/autocomplete/custom_product")
        .assert_successful()
        .assert_json_matches("length(results)", 3)
        .assert_json_matches("results[0].value", id(&product))
        .assert_json_matches("results[0].text", "foo")
        .get("/test/autocomplete/custom_product?query=bar")
        .assert_json_matches("length(results)", 2);
}

#[test]
fn testItExcludesTheValuesReadFromTheRequest() {
    let browser = Browser::new(CLASS);
    let products = create_many(product_factory(), 3, PhpArray::new());
    let first = id_string(&products[0]);

    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/excluded_values_product?{}",
            excluded(&[&first])
        ))
        .assert_successful()
        .assert_json_matches("length(results)", 2)
        .get(&format!(
            "/test/autocomplete/excluded_values_product?excluded={first}"
        ))
        .assert_successful()
        .assert_json_matches("length(results)", 3);
}

#[test]
fn testItCapsTheValuesReadFromTheRequest() {
    let browser = Browser::new(CLASS);
    let products = create_many(product_factory(), 3, PhpArray::new());

    // 500 unknown values, then one which is beyond the limit
    let values: Vec<String> = (100_001..=100_500)
        .map(|i| i.to_string())
        .chain([id_string(&products[0])])
        .collect();

    browser
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/excluded_values_product?{}",
            excluded(&values)
        ))
        .assert_successful()
        .assert_json_matches("length(results)", 3);
}
