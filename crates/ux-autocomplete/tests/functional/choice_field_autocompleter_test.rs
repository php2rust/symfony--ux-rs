//! `ChoiceFieldAutocompleterTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Functional/ChoiceFieldAutocompleterTest.php

use serde_json::Value as Json;

use crate::browser::Browser;

const CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Functional\\ChoiceFieldAutocompleterTest";

#[test]
fn testItReturnsBasicResults() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/color_autocomplete_type")
        .assert_successful()
        .assert_json_matches("length(results)", 5)
        .assert_json_matches("results[0].value", "red")
        .assert_json_matches("results[0].text", "Red");
}

#[test]
fn testItFiltersResults() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/color_autocomplete_type?query=re")
        .assert_successful()
        .assert_json_matches("length(results)", 2)
        .assert_json_matches("results[0].value", "red")
        .assert_json_matches("results[0].text", "Red")
        .assert_json_matches("results[1].value", "green")
        .assert_json_matches("results[1].text", "Green");
}

#[test]
fn testItPaginatesResults() {
    Browser::new(CLASS)
        .throw_exceptions()
        // max_results = 5, total = 12
        .get("/test/autocomplete/color_autocomplete_type")
        .assert_successful()
        .assert_json_matches("length(results)", 5)
        .get("/test/autocomplete/color_autocomplete_type?page=2")
        .assert_successful()
        .assert_json_matches("length(results)", 5)
        .get("/test/autocomplete/color_autocomplete_type?page=3")
        .assert_successful()
        .assert_json_matches("length(results)", 2)
        .assert_json_matches("next_page", Json::Null);
}

#[test]
fn testItIsCaseInsensitive() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/color_autocomplete_type?query=RED")
        .assert_successful()
        .assert_json_matches("length(results)", 1)
        .assert_json_matches("results[0].value", "red");
}

#[test]
fn testItReturnsEmptyResultsForNoMatch() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/color_autocomplete_type?query=nonexistent")
        .assert_successful()
        .assert_json_matches("length(results)", 0)
        .assert_json_matches("next_page", Json::Null);
}
