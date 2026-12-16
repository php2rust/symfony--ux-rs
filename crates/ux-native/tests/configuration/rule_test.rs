//! Port of `RuleTest`: `Rule::toArray()`.
//!
//! Upstream: symfony/ux-native tests/Configuration/RuleTest.php

use php_value::{PhpArray, php_array};
use symfony_ux_native::Rule;

#[test]
fn testToArrayWithAllValues() {
    let rule = Rule::new(
        Some(php_array!["/articles/.*", "/pages/.*"]),
        Some(php_array!["context" => "default", "pull_to_refresh_enabled" => true]),
    );

    assert_eq!(
        php_array![
            "patterns" => php_array!["/articles/.*", "/pages/.*"],
            "properties" => php_array!["context" => "default", "pull_to_refresh_enabled" => true],
        ],
        rule.to_array()
    );
}

#[test]
fn testToArrayWithPatternsOnly() {
    let rule = Rule::new(Some(php_array![".*"]), None);

    assert_eq!(php_array!["patterns" => php_array![".*"]], rule.to_array());
}

#[test]
fn testToArrayWithPropertiesOnly() {
    let rule = Rule::new(None, Some(php_array!["context" => "modal"]));

    assert_eq!(
        php_array!["properties" => php_array!["context" => "modal"]],
        rule.to_array()
    );
}

#[test]
fn testToArrayWithNoValues() {
    let rule = Rule::default();

    assert_eq!(PhpArray::new(), rule.to_array());
}
