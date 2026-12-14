//! Port of tests/RouteNormalizerTest.php.
//!
//! Upstream: symfony/ux-router tests/RouteNormalizerTest.php

use php_value::json::encode;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::{Arguments, Route};
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::{ReferenceType, UrlGenerator, UrlGeneratorInterface as _};
use symfony_ux_router::route_normalizer::RouteNormalizer;

/// `new Route($path, $defaults, $requirements, $options, $host,
/// $schemes)`.
fn route(
    path: &str,
    defaults: PhpArray,
    requirements: PhpArray,
    options: PhpArray,
    host: &str,
    schemes: &[&str],
) -> Route {
    Route::with(
        path,
        Arguments {
            defaults,
            requirements,
            options,
            host: host.into(),
            schemes: schemes.iter().map(|s| (*s).into()).collect(),
            ..Arguments::default()
        },
    )
    .unwrap()
}

/// `(array) $object`.
fn object_array(value: &Value) -> PhpArray {
    let Value::Object(object) = value else {
        panic!("an object, not {}", value.debug_type());
    };
    object.properties()
}

/// `$array[$key]`.
fn at<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    array.get(&Key::from(key)).expect("the key")
}

#[test]
fn testKeepsOnlyDefaultsUsedByTheGenerator() {
    let route = route(
        "/blog/{page}",
        php_array![
            "page" => 1,
            "_controller" => r"App\Controller\BlogController::list",
            "_locale" => "fr",
            "_canonical_route" => "blog",
            "_fragment" => "top",
            "unrelated" => "value",
        ],
        php_array![],
        php_array![],
        "",
        &[],
    );

    assert_eq!(
        php_array![
            "page" => 1,
            "_locale" => "fr",
            "_canonical_route" => "blog",
            "_fragment" => "top",
        ],
        object_array(at(&RouteNormalizer.normalize(&route).unwrap(), "defaults"))
    );
}

#[test]
fn testKeepsTheQueryDefaultOnlyWhenTheUrlGeneratorUsesIt() {
    let route = route(
        "/",
        php_array!["_query" => php_array!["sort" => "asc"]],
        php_array![],
        php_array![],
        "",
        &[],
    );
    let mut routes = RouteCollection::new();
    routes.add("route", route.clone(), 0);
    let url_generator_uses_it = UrlGenerator::new(routes, RequestContext::default(), None, None)
        .generate(b"route", PhpArray::new(), ReferenceType::AbsolutePath)
        .unwrap()
        .as_bytes()
        == b"/?sort=asc";

    assert_eq!(
        url_generator_uses_it,
        object_array(at(&RouteNormalizer.normalize(&route).unwrap(), "defaults"))
            .contains_key(&Key::from("_query"))
    );
}

#[test]
fn testEmptyDefaultsAreAnObject() {
    let route = route("/", php_array![], php_array![], php_array![], "", &[]);
    let defaults = at(&RouteNormalizer.normalize(&route).unwrap(), "defaults").clone();
    assert_eq!(
        Some("{}".to_owned()),
        encode(&defaults, 0, 512).unwrap().json
    );
}

#[test]
fn testConvertsRequirementsToJavaScript() {
    let route = route(
        "/blog/{slug}",
        php_array![],
        php_array![],
        php_array![],
        "",
        &[],
    );
    assert_eq!(
        &Value::Array(PhpArray::list([
            Value::Array(php_array!["variable", "/", "[^/]+", "slug"]),
            Value::Array(php_array!["text", "/blog"]),
        ])),
        at(&RouteNormalizer.normalize(&route).unwrap(), "tokens")
    );
}

#[test]
fn testUnsupportedRequirementBecomesNull() {
    let route = route(
        "/{name}",
        php_array![],
        php_array!["name" => r"\h+"],
        php_array![],
        "",
        &[],
    );
    let normalized = RouteNormalizer.normalize(&route).unwrap();
    let Value::Array(tokens) = at(&normalized, "tokens") else {
        panic!("tokens");
    };
    let Some(Value::Array(token)) = tokens.get(&Key::Int(0)) else {
        panic!("token 0");
    };
    assert_eq!(Some(&Value::Null), token.get(&Key::Int(2)));
}

#[test]
fn testHostTokensAndSchemes() {
    let route = route(
        "/",
        php_array![],
        php_array![],
        php_array![],
        "{sub}.example.com",
        &["HTTPS"],
    );
    let normalized = RouteNormalizer.normalize(&route).unwrap();

    assert_eq!(
        &Value::Array(PhpArray::list([
            Value::Array(php_array!["text", ".example.com"]),
            Value::Array(php_array!["variable", "", r"[^\.]+", "sub"]),
        ])),
        at(&normalized, "hostTokens")
    );
    assert_eq!(
        &Value::Array(php_array!["https"]),
        at(&normalized, "schemes")
    );
}

#[test]
fn testKeepsUtf8AndImportantFlags() {
    let route = route(
        "/{!page}",
        php_array!["page" => 1],
        php_array![],
        php_array!["utf8" => true],
        "",
        &[],
    );
    let normalized = RouteNormalizer.normalize(&route).unwrap();
    let Value::Array(tokens) = at(&normalized, "tokens") else {
        panic!("tokens");
    };

    assert_eq!(
        Some(&Value::Array(php_array![
            "variable", "/", "[^/]+", "page", true, true
        ])),
        tokens.get(&Key::Int(0))
    );
}
