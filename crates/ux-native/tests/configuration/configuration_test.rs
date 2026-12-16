//! Port of `ConfigurationTest`: `Configuration::toArray()`.
//!
//! Upstream: symfony/ux-native tests/Configuration/ConfigurationTest.php

use php_value::{PhpArray, php_array};
use symfony_ux_native::{Configuration, Rule};

#[test]
fn testToArrayWithAllValues() {
    let configuration = Configuration::new(
        Some(php_array![
            "use_local_db" => true,
            "cable" => php_array!["script_url" => "https://example.com/cable.js"],
        ]),
        Some(vec![Rule::new(
            Some(php_array![".*"]),
            Some(php_array!["context" => "default", "pull_to_refresh_enabled" => true]),
        )]),
    );

    assert_eq!(
        php_array![
            "settings" => php_array![
                "use_local_db" => true,
                "cable" => php_array!["script_url" => "https://example.com/cable.js"],
            ],
            "rules" => php_array![php_array![
                "patterns" => php_array![".*"],
                "properties" => php_array!["context" => "default", "pull_to_refresh_enabled" => true],
            ]],
        ],
        configuration.to_array()
    );
}

#[test]
fn testToArrayWithSettingsOnly() {
    let configuration = Configuration::new(Some(php_array!["use_local_db" => false]), None);

    assert_eq!(
        php_array!["settings" => php_array!["use_local_db" => false]],
        configuration.to_array()
    );
}

#[test]
fn testToArrayWithRulesOnly() {
    let configuration = Configuration::new(
        None,
        Some(vec![Rule::new(
            Some(php_array![".*"]),
            Some(php_array!["context" => "default"]),
        )]),
    );

    assert_eq!(
        php_array![
            "rules" => php_array![php_array![
                "patterns" => php_array![".*"],
                "properties" => php_array!["context" => "default"],
            ]],
        ],
        configuration.to_array()
    );
}

#[test]
fn testToArrayWithNoValues() {
    let configuration = Configuration::default();

    assert_eq!(PhpArray::new(), configuration.to_array());
}

#[test]
fn testToArrayWithMultipleRules() {
    let configuration = Configuration::new(
        None,
        Some(vec![
            Rule::new(
                Some(php_array!["/articles/.*"]),
                Some(php_array!["context" => "default"]),
            ),
            Rule::new(
                Some(php_array!["/admin/.*"]),
                Some(php_array!["context" => "modal"]),
            ),
            Rule::new(None, Some(php_array!["pull_to_refresh_enabled" => false])),
        ]),
    );

    assert_eq!(
        php_array![
            "rules" => php_array![
                php_array![
                    "patterns" => php_array!["/articles/.*"],
                    "properties" => php_array!["context" => "default"],
                ],
                php_array![
                    "patterns" => php_array!["/admin/.*"],
                    "properties" => php_array!["context" => "modal"],
                ],
                php_array!["properties" => php_array!["pull_to_refresh_enabled" => false]],
            ],
        ],
        configuration.to_array()
    );
}
