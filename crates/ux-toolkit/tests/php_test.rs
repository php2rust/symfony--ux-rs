//! The PHP built-ins of `src/php.rs`, against PHP's recorded answers.
//!
//! Upstream: none

use php_value::json::decode_assoc;
use php_value::{Key, Value};
use symfony_ux_toolkit::php::filter_validate_url;

#[test]
fn filter_validate_url_matches_php() {
    let json = include_bytes!("data/filter_validate_url.json");
    let Value::Array(cases) = decode_assoc(json, 512, false).unwrap() else {
        panic!("a list of cases");
    };
    let mismatches: Vec<String> = cases
        .iter()
        .filter_map(|(_, case)| {
            let Value::Array(case) = case else {
                panic!("a case object");
            };
            let url = case
                .get(&Key::from("url"))
                .and_then(Value::to_php_string)
                .unwrap();
            let url = url.to_string_lossy().into_owned();
            let valid = case.get(&Key::from("valid")).is_some_and(Value::is_truthy);
            (filter_validate_url(&url) != valid).then(|| format!("{url}: PHP says {valid}"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}
