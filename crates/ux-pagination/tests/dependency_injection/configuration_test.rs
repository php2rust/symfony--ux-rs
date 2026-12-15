//! Port of tests/DependencyInjection/ConfigurationTest.php.
//!
//! Upstream: symfony/ux-pagination tests/DependencyInjection/ConfigurationTest.php

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::{Class, Error, Processor};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_ux_pagination::ux_pagination_bundle::UxPaginationBundle;

use crate::dependency_injection::support::navigation_mode;

/// `processConfiguration($input)`.
fn process_configuration(input: PhpArray) -> Result<PhpArray, Error> {
    let container = ContainerBuilder::new();
    let configuration = UxPaginationBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
        .get_configuration(&[], &container)
        .unwrap();
    Processor::new().process_configuration(
        configuration.as_ref(),
        &php_array!["ux_pagination" => input],
    )
}

/// `$config[$key]`.
fn entry(config: &PhpArray, key: &str) -> Value {
    config.get(&Key::from(key)).cloned().unwrap_or_default()
}

/// `assertSame(['mode' => NavigationMode::$mode, 'size' => $size], $navigation)`.
fn assert_navigation(navigation: &Value, mode: &str, size: i64) {
    let navigation = navigation.as_array().expect("an array");
    let keys: Vec<Vec<u8>> = navigation
        .iter()
        .map(|(key, _)| key.bytes().to_vec())
        .collect();
    assert_eq!(vec![b"mode".to_vec(), b"size".to_vec()], keys);
    assert!(navigation_mode(mode).identical(&entry(navigation, "mode")));
    assert!(Value::from(size).identical(&entry(navigation, "size")));
}

/// `expectException(InvalidConfigurationException::class)` around
/// `processConfiguration($input)`; the message, for the tests that check
/// it.
fn invalid(input: PhpArray) -> String {
    let error = process_configuration(input).expect_err("an InvalidConfigurationException");
    assert!(error.class().is_a(&Class::InvalidConfiguration));
    String::from_utf8_lossy(error.get_message()).into_owned()
}

#[test]
fn testDefaultConfiguration() {
    let config = process_configuration(PhpArray::new()).unwrap();

    assert!(Value::from(20).identical(&entry(&config, "items_per_page")));
    assert!(Value::from(100_000).identical(&entry(&config, "max_offset")));
    assert!(Value::from("page").identical(&entry(&config, "page_parameter")));
    assert!(Value::from("cursor").identical(&entry(&config, "cursor_parameter")));
    assert_navigation(&entry(&config, "navigation"), "Sliding", 5);
    assert!(
        Value::from("@UXPagination/theme/default.html.twig").identical(&entry(&config, "theme"))
    );
    assert!(
        Value::Array(php_array!["secret" => "%kernel.secret%"])
            .identical(&entry(&config, "cursor"))
    );
    assert!(Value::Array(PhpArray::new()).identical(&entry(&config, "paginators")));
}

#[test]
fn testCustomConfiguration() {
    let config = process_configuration(php_array![
        "items_per_page" => 50,
        "max_offset" => 250_000,
        "page_parameter" => "p",
        "cursor_parameter" => "after",
        "navigation" => php_array!["mode" => "fixed", "size" => 9],
        "theme" => "@UXPagination/theme/bootstrap.html.twig",
        "cursor" => php_array!["secret" => "pagination-secret"],
        "paginators" => php_array![
            "blog" => php_array![
                "items_per_page" => 12,
                "navigation" => php_array!["size" => 7],
            ],
        ],
    ])
    .unwrap();

    assert!(Value::from(50).identical(&entry(&config, "items_per_page")));
    assert!(Value::from(250_000).identical(&entry(&config, "max_offset")));
    assert!(Value::from("p").identical(&entry(&config, "page_parameter")));
    assert!(Value::from("after").identical(&entry(&config, "cursor_parameter")));
    assert_navigation(&entry(&config, "navigation"), "Fixed", 9);
    assert!(
        Value::from("@UXPagination/theme/bootstrap.html.twig").identical(&entry(&config, "theme"))
    );
    assert!(
        Value::Array(php_array!["secret" => "pagination-secret"])
            .identical(&entry(&config, "cursor"))
    );
    assert!(
        Value::Array(php_array![
            "blog" => php_array![
                "items_per_page" => 12,
                "navigation" => php_array!["size" => 7],
            ],
        ])
        .identical(&entry(&config, "paginators"))
    );
}

#[test]
fn testItemsPerPageMinimum() {
    invalid(php_array!["items_per_page" => 0]);
}

#[test]
fn testItemsPerPageMustBePositive() {
    invalid(php_array!["items_per_page" => -5]);
}

#[test]
fn testMaximumOffsetCannotBeNegative() {
    invalid(php_array!["max_offset" => -1]);
}

#[rstest]
#[case::twig_theme(php_array!["theme" => ""])]
#[case::blank_twig_theme(php_array!["theme" => "   "])]
#[case::query_parameter(php_array!["page_parameter" => ""])]
#[case::blank_query_parameter(php_array!["page_parameter" => "   "])]
#[case::cursor_parameter(php_array!["cursor_parameter" => ""])]
#[case::named_paginator_query_parameter(
    php_array!["paginators" => php_array!["blog" => php_array!["page_parameter" => ""]]]
)]
#[case::blank_named_paginator_query_parameter(
    php_array!["paginators" => php_array!["blog" => php_array!["page_parameter" => "   "]]]
)]
#[case::named_paginator_cursor_parameter(
    php_array!["paginators" => php_array!["blog" => php_array!["cursor_parameter" => ""]]]
)]
fn testStringOptionsCannotBeEmpty(#[case] config: PhpArray) {
    invalid(config);
}

#[test]
fn testThemeMustBeASingleValue() {
    invalid(php_array![
        "theme" => php_array![
            "@UXPagination/theme/default.html.twig",
            "@UXPagination/theme/bootstrap.html.twig",
        ],
    ]);
}

#[test]
fn testTemplateIsNotAConfigurationOption() {
    let message = invalid(php_array!["template" => "@UXPagination/theme/bootstrap.html.twig"]);

    assert!(
        message.contains("Unrecognized option \"template\""),
        "{message}"
    );
}

#[test]
fn testThemeIsNotNestedUnderTwig() {
    let message = invalid(php_array![
        "twig" => php_array!["theme" => "@UXPagination/theme/bootstrap.html.twig"],
    ]);

    assert!(
        message.contains("Unrecognized option \"twig\""),
        "{message}"
    );
}

#[rstest]
#[case::twig_theme(php_array!["theme" => 123])]
#[case::query_parameter(php_array!["page_parameter" => false])]
#[case::cursor_parameter(php_array!["cursor_parameter" => 123])]
#[case::named_query_parameter(
    php_array!["paginators" => php_array!["blog" => php_array!["page_parameter" => 123]]]
)]
#[case::named_cursor_parameter(
    php_array!["paginators" => php_array!["blog" => php_array!["cursor_parameter" => false]]]
)]
fn testStringOptionsRejectNonStringScalars(#[case] config: PhpArray) {
    invalid(config);
}

#[test]
fn testItemsPerPageRejectsLookaheadOverflow() {
    invalid(php_array!["items_per_page" => i64::MAX]);
}

#[test]
fn testNamedItemsPerPageRejectsLookaheadOverflow() {
    invalid(php_array![
        "paginators" => php_array!["blog" => php_array!["items_per_page" => i64::MAX]],
    ]);
}

#[test]
fn testNavigationModeMustBeSupported() {
    invalid(php_array!["navigation" => php_array!["mode" => "unknown"]]);
}

#[test]
fn testNamedPaginatorValuesAreValidated() {
    invalid(php_array![
        "paginators" => php_array!["blog" => php_array!["navigation" => php_array!["size" => 0]]],
    ]);
}

#[test]
fn testPaginatorNameMustBeAValidAutowiringTarget() {
    let message = invalid(php_array!["paginators" => php_array!["1blog" => PhpArray::new()]]);

    assert!(
        message.contains("Invalid paginator name \"1blog\""),
        "{message}"
    );
}

#[test]
fn testPaginatorNamesMustNotResolveToTheSameAutowiringTarget() {
    let message = invalid(php_array![
        "paginators" => php_array![
            "blog-posts" => PhpArray::new(),
            "blog_posts" => PhpArray::new(),
        ],
    ]);

    assert!(
        message.contains(
            "Paginator names \"blog-posts\" and \"blog_posts\" resolve to the same autowiring target \"blogPosts\"."
        ),
        "{message}"
    );
}

#[test]
fn testTreeBuilderName() {
    let container = ContainerBuilder::new();
    let configuration = UxPaginationBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
        .get_configuration(&[], &container)
        .unwrap();

    assert_eq!(
        b"ux_pagination".as_slice(),
        configuration
            .get_config_tree_builder()
            .unwrap()
            .build_tree()
            .unwrap()
            .get_name()
            .as_bytes()
    );
}
