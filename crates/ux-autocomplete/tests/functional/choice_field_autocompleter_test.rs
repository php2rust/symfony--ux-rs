//! `ChoiceFieldAutocompleterTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Functional/ChoiceFieldAutocompleterTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "the browser (one test at a time) lives as long as the test"
)]

use serde_json::{Value as Json, json};

use crate::browser::Browser;
use crate::functional::excluded;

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
fn testItIsOnlyServedByTheRouteOfItsAttribute() {
    Browser::new(CLASS)
        .get("/alt/test/autocomplete/color_autocomplete_type")
        .assert_status(404);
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
fn testItUsesTheChoiceLabels() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/color_with_choice_label_autocomplete_type")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["Red", "Green"]))
        .get("/test/autocomplete/color_with_choice_label_autocomplete_type?query=gre")
        .assert_successful()
        .assert_json_matches("results[*].value", json!(["green"]))
        .get("/test/autocomplete/color_with_choice_label_autocomplete_type?query=ff0000")
        .assert_successful()
        .assert_json_matches("length(results)", 0);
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
fn testItListsPreferredChoicesFirst() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get("/test/autocomplete/color_with_preferred_choices_autocomplete_type")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["Pink", "Blue", "Red"]))
        .get("/test/autocomplete/color_with_preferred_choices_autocomplete_type?page=2")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["Green", "Yellow", "Orange"]))
        .assert_json_matches("next_page", Json::Null)
        .get("/test/autocomplete/color_with_preferred_choices_autocomplete_type?query=n")
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["Pink", "Green", "Orange"]));
}

#[test]
fn testItExcludesTheGivenValuesBeforePaginating() {
    let browser = Browser::new(CLASS);
    browser
        .throw_exceptions()
        // max_results = 5, total = 12, 10 once excluded
        .get(&format!(
            "/test/autocomplete/color_autocomplete_type?{}",
            excluded(&["red", "green"])
        ))
        .assert_successful()
        .assert_json_matches(
            "results[*].value",
            json!(["blue", "yellow", "purple", "orange", "pink"]),
        );

    let next_page = browser.json()["next_page"]
        .as_str()
        .expect("a next page")
        .to_owned();

    browser
        .get(&next_page)
        .assert_successful()
        .assert_json_matches(
            "results[*].value",
            json!(["brown", "black", "white", "gray", "cyan"]),
        )
        .assert_json_matches("next_page", Json::Null);
}

#[test]
fn testItListsPreferredChoicesFirstOnceTheExcludedValuesAreRemoved() {
    Browser::new(CLASS)
        .throw_exceptions()
        .get(&format!(
            "/test/autocomplete/color_with_preferred_choices_autocomplete_type?{}",
            excluded(&["blue"])
        ))
        .assert_successful()
        .assert_json_matches("results[*].text", json!(["Pink", "Red", "Green"]));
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
