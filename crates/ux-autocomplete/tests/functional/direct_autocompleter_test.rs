//! `DirectAutocompleterTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Functional/DirectAutocompleterTest.php

use serde_json::Value as Json;

use crate::browser::Browser;

const CLASS: &str = "Symfony\\UX\\Autocomplete\\Tests\\Functional\\DirectAutocompleterTest";

#[test]
fn testItReturnsBasicResults() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/in_memory_colors")
        .assert_successful()
        .assert_json_matches("length(results)", 5)
        .assert_json_matches("results[0].value", "red")
        .assert_json_matches("results[0].text", "Red");
}

#[test]
fn testItFiltersResults() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/in_memory_colors?query=re")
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
        .get("/test/autocomplete/in_memory_colors")
        .assert_successful()
        .assert_json_matches("length(results)", 5)
        .get("/test/autocomplete/in_memory_colors?page=2")
        .assert_successful()
        .assert_json_matches("length(results)", 5)
        .get("/test/autocomplete/in_memory_colors?page=3")
        .assert_successful()
        .assert_json_matches("length(results)", 2)
        .assert_json_matches("next_page", Json::Null);
}

#[test]
fn testItReturnsEmptyResultsForNoMatch() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/in_memory_colors?query=nonexistent")
        .assert_successful()
        .assert_json_matches("length(results)", 0)
        .assert_json_matches("next_page", Json::Null);
}
