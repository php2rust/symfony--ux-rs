//! Port of tests/RouteFilterTest.php.
//!
//! Upstream: symfony/ux-router tests/RouteFilterTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_routing::route::{Arguments, Route};
use symfony_ux_router::route_filter::RouteFilter;

#[rstest]
#[case::nothing_is_exposed_by_default(false, &[], "app_home", php_array![], php_array![])]
#[case::matching_pattern(true, &["app_*"], "app_home", php_array![], php_array![])]
#[case::non_matching_pattern(false, &["app_*"], "admin_home", php_array![], php_array![])]
#[case::exact_name(true, &["app_home"], "app_home", php_array![], php_array![])]
#[case::patterns_are_anchored(false, &["home"], "app_home", php_array![], php_array![])]
#[case::wildcard_in_the_middle(true, &["app_*_show"], "app_blog_show", php_array![], php_array![])]
#[case::excluded_pattern(false, &["app_*", "!app_admin_*"], "app_admin_users", php_array![], php_array![])]
#[case::exclusion_alone_exposes_nothing(false, &["!app_admin_*"], "app_home", php_array![], php_array![])]
#[case::expose_option_without_pattern(true, &[], "legacy_search", php_array!["expose" => true], php_array![])]
#[case::expose_option_wins_over_an_exclusion(true, &["app_*", "!app_admin_*"], "app_admin_users", php_array!["expose" => true], php_array![])]
#[case::disabled_expose_option_wins_over_a_pattern(false, &["app_*"], "app_home", php_array!["expose" => false], php_array![])]
#[case::non_boolean_expose_option_is_ignored(false, &[], "app_home", php_array!["expose" => "true"], php_array![])]
#[case::regex_characters_are_literal(false, &["app.home"], "appXhome", php_array![], php_array![])]
#[case::blank_patterns_are_ignored(false, &["  ", ""], "app_home", php_array![], php_array![])]
#[case::star_exposes_everything(true, &["*"], "_profiler", php_array![], php_array![])]
#[case::localized_route_by_its_canonical_name(true, &["app_about"], "app_about.en", php_array![], php_array!["_canonical_route" => "app_about"])]
#[case::localized_route_by_its_variant_name(true, &["app_about.en"], "app_about.en", php_array![], php_array!["_canonical_route" => "app_about"])]
#[case::localized_route_excluded_by_its_canonical_name(false, &["app_*", "!app_about"], "app_about.fr", php_array![], php_array!["_canonical_route" => "app_about"])]
fn testIsExposed(
    #[case] expected: bool,
    #[case] patterns: &[&str],
    #[case] name: &str,
    #[case] options: PhpArray,
    #[case] defaults: PhpArray,
) {
    let route = Route::with(
        "/",
        Arguments {
            defaults,
            options,
            ..Arguments::default()
        },
    )
    .unwrap();
    assert_eq!(
        expected,
        RouteFilter::new(patterns)
            .unwrap()
            .is_exposed(name.as_bytes(), &route)
    );
}
