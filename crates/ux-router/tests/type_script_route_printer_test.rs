//! Port of tests/TypeScriptRoutePrinterTest.php.
//!
//! Upstream: symfony/ux-router tests/TypeScriptRoutePrinterTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_routing::route::{Arguments, Route};
use symfony_ux_router::type_script_route_printer::TypeScriptRoutePrinter;

/// `new Route($path, $defaults, $requirements, [], $host)`.
fn route(path: &str, defaults: PhpArray, requirements: PhpArray, host: &str) -> Route {
    Route::with(
        path,
        Arguments {
            defaults,
            requirements,
            host: host.into(),
            ..Arguments::default()
        },
    )
    .unwrap()
}

#[rstest]
#[case::no_variable(route("/", php_array![], php_array![], ""), "Route")]
#[case::required_variable(route("/blog/{slug}", php_array![], php_array![], ""), r#"Route<{ "slug": string | number }>"#)]
#[case::variable_with_a_default(route("/blog/{page}", php_array!["page" => 1], php_array![], ""), r#"Route<{ "page"?: string | number }>"#)]
#[case::regex_requirement(route("/{id}", php_array![], php_array!["id" => r"\d+"], ""), r#"Route<{ "id": string | number }>"#)]
#[case::literal_requirement(route("/{format}", php_array![], php_array!["format" => "json|xml"], ""), r#"Route<{ "format": "json" | "xml" }>"#)]
#[case::numeric_literal_requirement(route("/{v}", php_array![], php_array!["v" => "1|2"], ""), r#"Route<{ "v": "1" | 1 | "2" | 2 }>"#)]
#[case::escaped_literal_requirement(route("/{l}", php_array![], php_array!["l" => r"en\-GB|fr"], ""), r#"Route<{ "l": "en-GB" | "fr" }>"#)]
#[case::locale_variable_is_always_optional(route("/{_locale}/home", php_array![], php_array!["_locale" => "en|fr"], ""), r#"Route<{ "_locale"?: "en" | "fr" }>"#)]
#[case::host_variable(route("/", php_array![], php_array![], "{sub}.example.com"), r#"Route<{ "sub": string | number }>"#)]
#[case::host_and_path_variables(route("/{id}", php_array![], php_array![], "{sub}.example.com"), r#"Route<{ "sub": string | number; "id": string | number }>"#)]
#[case::localized_route(route("/a-propos", php_array!["_locale" => "fr", "_canonical_route" => "about"], php_array!["_locale" => "fr"], ""), r#"Route<{ "_locale"?: "fr" }, "about">"#)]
#[case::localized_route_with_a_locale_variable(route("/{_locale}/x", php_array!["_locale" => "fr", "_canonical_route" => "x"], php_array!["_locale" => "fr"], ""), r#"Route<{ "_locale"?: "fr" }, "x">"#)]
#[case::canonical_route_without_locale(route("/x", php_array!["_canonical_route" => "x"], php_array![], ""), r#"Route<Record<never, never>, "x">"#)]
fn testPrint(#[case] route: Route, #[case] expected: &str) {
    assert_eq!(expected, TypeScriptRoutePrinter.print(&route).unwrap());
}
