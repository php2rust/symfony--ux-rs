//! Port of tests/UrlGeneratorParityTest.php: the fixture the JavaScript
//! generator's tests read (`assets/test/fixtures/parity.json`, copied to
//! `tests/data/parity.json`) must be what this port gives: the
//! normalized routes, and for each case what symfony-routing's
//! `UrlGenerator` generates or throws.
//!
//! Upstream: symfony/ux-router tests/UrlGeneratorParityTest.php

use php_value::json::{
    EncodeFailure, JSON_PRETTY_PRINT, JSON_THROW_ON_ERROR, JSON_UNESCAPED_SLASHES,
    JSON_UNESCAPED_UNICODE, encode,
};
use php_value::object::StdClass;
use php_value::ops::to_int;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_routing::exception::Class;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::{Arguments, Route};
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::{ReferenceType, UrlGenerator, UrlGeneratorInterface as _};
use symfony_ux_router::javascript_regex_converter;
use symfony_ux_router::route_normalizer::RouteNormalizer;

/// `FIXTURE`.
const FIXTURE: &str = include_str!("data/parity.json");

/// `DEFAULT_LOCALE`.
const DEFAULT_LOCALE: &str = "fr";

/// `DEFAULT_CONTEXT`: the JavaScript context always carries a locale
/// (from `<html lang>`, "en" by default), so the PHP one does too.
fn default_context() -> PhpArray {
    php_array![
        "baseUrl" => "",
        "pathInfo" => "/",
        "host" => "localhost",
        "scheme" => "http",
        "httpPort" => 80,
        "httpsPort" => 443,
        "parameters" => php_array!["_locale" => "en"],
    ]
}

/// `REFERENCE_TYPES[$referenceType]`.
fn reference_type(name: &str) -> ReferenceType {
    match name {
        "path" => ReferenceType::AbsolutePath,
        "relative" => ReferenceType::RelativePath,
        "url" => ReferenceType::AbsoluteUrl,
        "network" => ReferenceType::NetworkPath,
        other => panic!("reference type {other}"),
    }
}

/// One case of `provideCases()`: its description, route name,
/// parameters, reference type and context.
type Case = (&'static str, &'static str, PhpArray, &'static str, PhpArray);

/// `provideCases()`.
#[expect(clippy::too_many_lines, reason = "upstream's list of cases")]
fn provide_cases() -> Vec<Case> {
    let none = PhpArray::new;
    let path_info = |p: &str| php_array!["pathInfo" => p];
    let locale = |l: &str| php_array!["parameters" => php_array!["_locale" => l]];
    vec![
        ("static path", "static", none(), "path", none()),
        ("static url", "static", none(), "url", none()),
        ("static network path", "static", none(), "network", none()),
        (
            "relative path",
            "static",
            none(),
            "relative",
            path_info("/blog/foo"),
        ),
        (
            "relative path to the current page",
            "static",
            none(),
            "relative",
            path_info("/static/path"),
        ),
        (
            "relative path to a parent directory",
            "blog_list",
            none(),
            "relative",
            path_info("/blog/2/comments"),
        ),
        (
            "relative path starting with a colon segment",
            "colon",
            none(),
            "relative",
            path_info("/"),
        ),
        (
            "variable",
            "blog_show",
            php_array!["slug" => "hello"],
            "path",
            none(),
        ),
        (
            "missing mandatory parameter",
            "blog_show",
            none(),
            "path",
            none(),
        ),
        (
            "missing host and path parameters",
            "host_and_path",
            none(),
            "path",
            none(),
        ),
        (
            "null mandatory parameter",
            "blog_show",
            php_array!["slug" => Value::Null],
            "path",
            none(),
        ),
        (
            "optional variable omitted",
            "blog_list",
            none(),
            "path",
            none(),
        ),
        (
            "optional variable given",
            "blog_list",
            php_array!["page" => 2],
            "path",
            none(),
        ),
        (
            "optional variable equal to its default",
            "blog_list",
            php_array!["page" => "1"],
            "path",
            none(),
        ),
        (
            "optional variable set to null",
            "blog_list",
            php_array!["page" => Value::Null],
            "path",
            none(),
        ),
        (
            "optional variable set to zero",
            "blog_list",
            php_array!["page" => 0],
            "path",
            none(),
        ),
        (
            "requirement not met",
            "blog_list",
            php_array!["page" => "abc"],
            "path",
            none(),
        ),
        (
            "default requirement not met",
            "blog_show",
            php_array!["slug" => ""],
            "path",
            none(),
        ),
        (
            "trailing optional variables",
            "archive",
            php_array!["month" => 3],
            "path",
            none(),
        ),
        (
            "all optional variables omitted",
            "archive",
            none(),
            "path",
            none(),
        ),
        ("important variable", "important", none(), "path", none()),
        (
            "utf-8 variable",
            "category",
            php_array!["name" => "café"],
            "path",
            none(),
        ),
        (
            "utf-8 word requirement",
            "word",
            php_array!["name" => "élan"],
            "path",
            none(),
        ),
        (
            "utf-8 digit requirement",
            "number",
            php_array!["value" => "٣٤"],
            "path",
            none(),
        ),
        (
            "look-around requirement ignored",
            "lookahead",
            php_array!["id" => "new"],
            "path",
            none(),
        ),
        (
            "localized route from context locale",
            "about",
            none(),
            "path",
            locale("fr"),
        ),
        (
            "localized route from parameter",
            "about",
            php_array!["_locale" => "en"],
            "path",
            locale("fr"),
        ),
        (
            "localized route with region fallback",
            "about",
            none(),
            "path",
            locale("fr_CA"),
        ),
        (
            "localized variant called directly",
            "about.fr",
            none(),
            "path",
            none(),
        ),
        (
            "localized route without matching locale",
            "about",
            php_array!["_locale" => "de"],
            "path",
            none(),
        ),
        (
            "localized route from the default locale with an empty locale parameter",
            "about",
            php_array!["_locale" => ""],
            "path",
            none(),
        ),
        (
            "localized route from the default locale with an empty context locale",
            "about",
            none(),
            "path",
            locale(""),
        ),
        (
            "locale variable from context",
            "locale_home",
            none(),
            "path",
            locale("fr"),
        ),
        (
            "locale variable from parameter",
            "locale_home",
            php_array!["_locale" => "en"],
            "path",
            locale("fr"),
        ),
        (
            "locale variable not met",
            "locale_home",
            php_array!["_locale" => "de"],
            "path",
            none(),
        ),
        (
            "locale on a non-localized route",
            "static",
            php_array!["_locale" => "fr"],
            "path",
            none(),
        ),
        (
            "locale equal to a non-variable default",
            "french",
            php_array!["_locale" => "fr"],
            "path",
            none(),
        ),
        (
            "locale different from a non-variable default",
            "french",
            php_array!["_locale" => "en"],
            "path",
            none(),
        ),
        ("host with default variable", "host", none(), "url", none()),
        (
            "host differing from context",
            "host",
            none(),
            "path",
            none(),
        ),
        (
            "host matching context",
            "host",
            none(),
            "path",
            php_array!["host" => "www.example.com"],
        ),
        (
            "host variable",
            "host",
            php_array!["sub" => "m"],
            "path",
            none(),
        ),
        (
            "host requirement not met",
            "host",
            php_array!["sub" => "api"],
            "path",
            none(),
        ),
        (
            "required scheme from another scheme",
            "secure",
            none(),
            "path",
            none(),
        ),
        (
            "required scheme from the same scheme",
            "secure",
            none(),
            "path",
            php_array!["scheme" => "https"],
        ),
        (
            "custom http port",
            "static",
            none(),
            "url",
            php_array!["httpPort" => 8080],
        ),
        (
            "custom https port",
            "static",
            none(),
            "url",
            php_array!["scheme" => "https", "httpsPort" => 8443],
        ),
        (
            "base url",
            "static",
            none(),
            "path",
            php_array!["baseUrl" => "/app.php"],
        ),
        (
            "base url in absolute url",
            "static",
            none(),
            "url",
            php_array!["baseUrl" => "/sub"],
        ),
        ("default fragment", "fragment", none(), "path", none()),
        (
            "fragment parameter",
            "static",
            php_array!["_fragment" => "a b/c?d@e"],
            "path",
            none(),
        ),
        (
            "query parameter",
            "static",
            php_array!["_query" => php_array!["sort" => "desc", "page" => 2]],
            "path",
            none(),
        ),
        (
            "extra parameters",
            "blog_show",
            php_array!["slug" => "hello", "foo" => "bar", "empty" => Value::Null],
            "path",
            none(),
        ),
        (
            "nested extra parameters",
            "static",
            php_array!["filters" => php_array!["tags" => php_array!["a", "b"], "author" => "me"]],
            "path",
            none(),
        ),
        (
            "boolean extra parameters",
            "static",
            php_array!["yes" => true, "no" => false],
            "path",
            none(),
        ),
        (
            "special characters in query",
            "static",
            php_array!["q" => "a b&c=d/e?f@g:h!i;j,k*l+m#n"],
            "path",
            none(),
        ),
        (
            "special characters in path",
            "files",
            php_array!["path" => "a b/c@d:e;f,g=h+i!j*k|l'm(n)o~p#q?r"],
            "path",
            none(),
        ),
        (
            "dot segments",
            "files",
            php_array!["path" => "a/../b/./c"],
            "path",
            none(),
        ),
        (
            "single dot segment",
            "files",
            php_array!["path" => "."],
            "path",
            none(),
        ),
        (
            "trailing dot segment",
            "files",
            php_array!["path" => "a/.."],
            "path",
            none(),
        ),
        (
            "dots that are not a segment",
            "files",
            php_array!["path" => ".a/b../..."],
            "path",
            none(),
        ),
        (
            "dot completed by the following text",
            "dotted",
            php_array!["name" => ".", "extension" => "txt"],
            "path",
            none(),
        ),
        (
            "dot after a dot prefix",
            "dotted",
            php_array!["name" => "a", "extension" => "."],
            "path",
            none(),
        ),
        (
            "empty value after a dot prefix",
            "dotted",
            php_array!["name" => "a", "extension" => ""],
            "path",
            none(),
        ),
        (
            "encoded slash stays encoded",
            "files",
            php_array!["path" => "a%2Fb"],
            "path",
            none(),
        ),
        (
            "encoded slash checked as a slash against the requirement",
            "blog_show",
            php_array!["slug" => "1%2Fdelete"],
            "path",
            none(),
        ),
        (
            "lowercase encoded slash checked as is against the requirement",
            "blog_show",
            php_array!["slug" => "1%2fdelete"],
            "path",
            none(),
        ),
        (
            "encoded slashes around dot segments",
            "files",
            php_array!["path" => "..%2F..%2Fadmin"],
            "path",
            none(),
        ),
        (
            "encoded slash after a dot segment from the next parameter",
            "adjacent",
            php_array!["first" => "..", "second" => "%2Fadmin"],
            "path",
            none(),
        ),
        (
            "path starting with two slashes",
            "catch_all",
            php_array!["path" => "/evil.example/x"],
            "path",
            none(),
        ),
        (
            "path starting with two slashes after a base url",
            "catch_all",
            php_array!["path" => "/evil.example"],
            "path",
            php_array!["baseUrl" => "/app.php"],
        ),
        (
            "path starting with two slashes in a url",
            "catch_all",
            php_array!["path" => "/evil.example"],
            "url",
            none(),
        ),
        (
            "path starting with two slashes in a relative path",
            "catch_all",
            php_array!["path" => "/evil.example"],
            "relative",
            php_array!["pathInfo" => "/blog/foo"],
        ),
        (
            "host with a slash",
            "host_and_path",
            php_array!["tenant" => "evil/", "id" => 1],
            "url",
            none(),
        ),
        (
            "host with a fragment",
            "host_and_path",
            php_array!["tenant" => "evil#", "id" => 1],
            "url",
            none(),
        ),
        (
            "host with a backslash",
            "host_and_path",
            php_array!["tenant" => "evil\\", "id" => 1],
            "url",
            none(),
        ),
        (
            "host with an at sign",
            "host_and_path",
            php_array!["tenant" => "user@evil", "id" => 1],
            "url",
            none(),
        ),
        (
            "host with a port",
            "any_host",
            php_array!["host" => "evil.example:8080"],
            "url",
            none(),
        ),
        (
            "host with a fullwidth dot",
            "host_and_path",
            php_array!["tenant" => "evil．example", "id" => 1],
            "url",
            none(),
        ),
        (
            "host with an ideographic dot",
            "host_and_path",
            php_array!["tenant" => "evil。example", "id" => 1],
            "url",
            none(),
        ),
        (
            "host with a halfwidth ideographic dot",
            "host_and_path",
            php_array!["tenant" => "evil｡example", "id" => 1],
            "url",
            none(),
        ),
        (
            "host with a space",
            "host_and_path",
            php_array!["tenant" => "evil example", "id" => 1],
            "network",
            none(),
        ),
        (
            "ipv6 host",
            "any_host",
            php_array!["host" => "[2001:db8::1]"],
            "url",
            none(),
        ),
        (
            "invalid ipv6 host",
            "any_host",
            php_array!["host" => "[evil.example]"],
            "url",
            none(),
        ),
        (
            "unclosed ipv6 host",
            "any_host",
            php_array!["host" => "[::1"],
            "url",
            none(),
        ),
        (
            "plain host",
            "any_host",
            php_array!["host" => "sub.example.org"],
            "url",
            none(),
        ),
        ("unknown route", "unknown", none(), "path", none()),
    ]
}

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

/// `createRoutes()`.
#[expect(clippy::too_many_lines, reason = "upstream's list of routes")]
fn create_routes() -> RouteCollection {
    let none = PhpArray::new;
    let utf8 = || php_array!["utf8" => true];
    let mut routes = RouteCollection::new();
    let mut add = |name: &str, route: Route| routes.add(name, route, 0);
    add(
        "static",
        route("/static/path", none(), none(), none(), "", &[]),
    );
    add("colon", route("/x:y", none(), none(), none(), "", &[]));
    add(
        "blog_show",
        route("/blog/{slug}", none(), none(), none(), "", &[]),
    );
    add(
        "blog_list",
        route(
            "/blog/{page}",
            php_array!["page" => 1],
            php_array!["page" => r"\d+"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "archive",
        route(
            "/archive/{year}/{month}",
            php_array!["year" => 2026, "month" => 1],
            none(),
            none(),
            "",
            &[],
        ),
    );
    add(
        "important",
        route(
            "/important/{!page}",
            php_array!["page" => 1],
            none(),
            none(),
            "",
            &[],
        ),
    );
    add(
        "category",
        route("/category/{name}", none(), none(), utf8(), "", &[]),
    );
    add(
        "word",
        route(
            "/word/{name}",
            none(),
            php_array!["name" => r"\w+"],
            utf8(),
            "",
            &[],
        ),
    );
    add(
        "number",
        route(
            "/number/{value}",
            none(),
            php_array!["value" => r"\d+"],
            utf8(),
            "",
            &[],
        ),
    );
    add(
        "lookahead",
        route(
            "/look/{id}",
            none(),
            php_array!["id" => r"(?!new)\w+"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "about.en",
        route(
            "/about",
            php_array!["_locale" => "en", "_canonical_route" => "about"],
            php_array!["_locale" => "en"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "about.fr",
        route(
            "/a-propos",
            php_array!["_locale" => "fr", "_canonical_route" => "about"],
            php_array!["_locale" => "fr"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "locale_home",
        route(
            "/{_locale}/home",
            none(),
            php_array!["_locale" => "en|fr"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "french",
        route(
            "/french",
            php_array!["_locale" => "fr"],
            none(),
            none(),
            "",
            &[],
        ),
    );
    add(
        "host",
        route(
            "/host",
            php_array!["sub" => "www"],
            php_array!["sub" => "www|m"],
            none(),
            "{sub}.example.com",
            &[],
        ),
    );
    add(
        "host_and_path",
        route(
            "/users/{id}",
            none(),
            none(),
            none(),
            "{tenant}.example.com",
            &[],
        ),
    );
    add(
        "secure",
        route("/secure", none(), none(), none(), "", &["https"]),
    );
    add(
        "fragment",
        route(
            "/fragment",
            php_array!["_fragment" => "top"],
            none(),
            none(),
            "",
            &[],
        ),
    );
    add(
        "files",
        route(
            "/files/{path}",
            none(),
            php_array!["path" => ".+"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "dotted",
        route(
            "/dotted/{name}.{extension}",
            none(),
            php_array!["name" => ".+", "extension" => ".*"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "catch_all",
        route(
            "/{path}",
            none(),
            php_array!["path" => ".+"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "adjacent",
        route(
            "/adjacent/{first}{second}",
            none(),
            php_array!["first" => "[^/]+", "second" => ".+"],
            none(),
            "",
            &[],
        ),
    );
    add(
        "any_host",
        route(
            "/any",
            none(),
            php_array!["host" => ".+"],
            none(),
            "{host}",
            &[],
        ),
    );
    routes
}

/// `$array[$key]`.
fn at(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or_default()
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `array_replace($base, $replacements)` (one level).
fn array_replace(mut base: PhpArray, replacements: &PhpArray) -> PhpArray {
    for (key, value) in replacements.iter() {
        base.insert(key.clone(), value.clone());
    }
    base
}

/// The message of an `InvalidParameterException` as JavaScript reports
/// it: the requirement it actually checked, i.e. the converted one.
fn converted_message(routes: &RouteCollection, message: &str) -> String {
    let route_name = message
        .split_once("for route \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(name, _)| name)
        .expect("the route");
    let utf8 = routes
        .get(route_name.as_bytes())
        .unwrap()
        .and_then(|route| route.option(b"utf8"))
        .is_some_and(Value::is_truthy);
    // preg_replace_callback('/must match "(.*)" \("/s', ...): the greedy
    // group ends at the last `" ("`.
    let head = "must match \"";
    let tail = "\" (\"";
    let (Some(start), Some(end)) = (message.find(head), message.rfind(tail)) else {
        return message.to_owned();
    };
    let requirement = &message[start + head.len()..end];
    let converted = javascript_regex_converter::convert(requirement.as_bytes(), utf8).map_or_else(
        || requirement.to_owned(),
        |c| String::from_utf8_lossy(&c).into_owned(),
    );
    format!("{}{head}{converted}{}", &message[..start], &message[end..])
}

/// `generate($routes, $name, $parameters, $referenceType, $context)`.
fn generate(
    routes: &RouteCollection,
    name: &str,
    parameters: &PhpArray,
    reference: &str,
    context: &PhpArray,
) -> PhpArray {
    let mut request_context = RequestContext::new(
        text(&at(context, "baseUrl")),
        "GET",
        text(&at(context, "host")),
        text(&at(context, "scheme")),
        to_int(&at(context, "httpPort")),
        to_int(&at(context, "httpsPort")),
        text(&at(context, "pathInfo")),
        "",
        None,
    );
    request_context.set_parameters(
        at(context, "parameters")
            .as_array()
            .cloned()
            .unwrap_or_default(),
    );

    let generator = UrlGenerator::new(
        routes.clone(),
        request_context,
        None,
        Some(DEFAULT_LOCALE.into()),
    );
    match generator.generate(
        name.as_bytes(),
        parameters.clone(),
        reference_type(reference),
    ) {
        Ok(url) => php_array!["expected" => Value::String(url)],
        Err(e) => {
            let message = e.message().to_string_lossy().into_owned();
            let (error, message) = match e.class() {
                Class::RouteNotFound => ("RouteNotFoundError", message),
                Class::MissingMandatoryParameters => ("MissingMandatoryParametersError", message),
                Class::InvalidParameter => {
                    ("InvalidParameterError", converted_message(routes, &message))
                }
                other => panic!("{other:?}: {message}"),
            };
            php_array!["error" => php_array!["name" => error, "message" => message]]
        }
    }
}

#[test]
fn testFixtureIsUpToDate() {
    let routes = create_routes();
    let normalizer = RouteNormalizer;
    let mut fixture_routes = PhpArray::new();
    for (name, route) in routes.all() {
        fixture_routes.insert(
            Key::from_bytes(name.as_bytes()),
            Value::Array(normalizer.normalize(route).unwrap()),
        );
    }

    let mut cases = PhpArray::new();
    for (description, name, parameters, reference, context) in provide_cases() {
        let context = array_replace(default_context(), &context);
        let mut fixture_context = php_array![
            "parameters" => StdClass::object(at(&context, "parameters").as_array().cloned().unwrap_or_default()),
        ];
        for (key, value) in context.iter() {
            if !fixture_context.contains_key(key) {
                fixture_context.insert(key.clone(), value.clone());
            }
        }
        let mut case = php_array![
            "description" => description,
            "name" => name,
            "parameters" => StdClass::object(parameters.clone()),
            "referenceType" => reference,
            "context" => fixture_context,
        ];
        for (key, value) in generate(&routes, name, &parameters, reference, &context).iter() {
            if !case.contains_key(key) {
                case.insert(key.clone(), value.clone());
            }
        }
        cases.push(Value::Array(case)).unwrap();
    }

    let fixture = php_array![
        "defaultLocale" => DEFAULT_LOCALE,
        "routes" => fixture_routes,
        "cases" => cases,
    ];
    let json = match encode(
        &Value::Array(fixture),
        JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR,
        512,
    ) {
        Ok(encoded) => encoded.json.unwrap_or_default(),
        Err(EncodeFailure::Json { error, .. }) => panic!("{}", error.message()),
        Err(EncodeFailure::Thrown(thrown)) => panic!("{}", thrown.message.to_string_lossy()),
    } + "\n";

    assert_eq!(FIXTURE, json);
}
