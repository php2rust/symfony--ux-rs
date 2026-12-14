//! Port of `Symfony\UX\Router\RouteNormalizer`: a route as the data the
//! JavaScript URL generator reads (its tokens, its kept defaults, its
//! host tokens and schemes).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router src/RouteNormalizer.php

use std::sync::OnceLock;

use php_value::object::StdClass;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::{ReferenceType, UrlGenerator, UrlGeneratorInterface as _};

use crate::error::Error;
use crate::javascript_regex_converter;

/// `RouteNormalizer::class`.
pub const CLASS: &str = "Symfony\\UX\\Router\\RouteNormalizer";

/// `GENERATOR_DEFAULTS`.
const GENERATOR_DEFAULTS: [&str; 3] = ["_canonical_route", "_fragment", "_locale"];

/// `final class RouteNormalizer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RouteNormalizer;

impl RouteNormalizer {
    /// `normalize($route)`: `['tokens' => ..., 'defaults' => (object)
    /// ..., 'hostTokens' => ..., 'schemes' => ...]`.
    ///
    /// # Errors
    ///
    /// What compiling the route throws.
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn normalize(self, route: &Route) -> Result<PhpArray, Error> {
        let mut route = route.clone();
        let compiled_route = route.compile()?.clone();

        let mut kept_defaults: Vec<Key> = compiled_route
            .variables()
            .values()
            .filter_map(|v| v.to_php_string().map(|s| Key::from_bytes(s.as_bytes())))
            .collect();
        kept_defaults.extend(GENERATOR_DEFAULTS.map(Key::from));
        if url_generator_uses_query_default() {
            kept_defaults.push(Key::from("_query"));
        }

        let mut defaults = PhpArray::new();
        for (key, value) in route.defaults().iter() {
            if kept_defaults.contains(key) {
                defaults.insert(key.clone(), value.clone());
            }
        }

        Ok(php_array![
            "tokens" => Value::Array(normalize_tokens(compiled_route.tokens())),
            "defaults" => StdClass::object(defaults),
            "hostTokens" => Value::Array(normalize_tokens(compiled_route.host_tokens())),
            "schemes" => Value::Array(route.schemes().clone()),
        ])
    }
}

/// `normalizeTokens($tokens)`: the requirement of each variable token as
/// a JavaScript regex (`null` when it has none).
fn normalize_tokens(tokens: &PhpArray) -> PhpArray {
    let mut normalized = PhpArray::new();
    for (i, token) in tokens.iter() {
        let mut token = token.clone();
        if let Value::Array(array) = &mut token
            && array
                .get(&Key::Int(0))
                .and_then(Value::to_php_string)
                .is_some_and(|t| t.as_bytes() == b"variable")
        {
            let regex = array
                .get(&Key::Int(2))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            let utf8 = array.get(&Key::Int(4)).is_some_and(Value::is_truthy);
            let converted = javascript_regex_converter::convert(regex.as_bytes(), utf8)
                .map_or(Value::Null, Value::string);
            array.insert(Key::Int(2), converted);
        }
        normalized.insert(i.clone(), token);
    }
    normalized
}

/// `urlGeneratorUsesQueryDefault()`: older versions of symfony/routing
/// ignore a `_query` route default, so the JavaScript generator must
/// ignore it too.
fn url_generator_uses_query_default() -> bool {
    static USES: OnceLock<bool> = OnceLock::new();
    *USES.get_or_init(|| {
        let mut routes = RouteCollection::new();
        let Ok(mut route) = Route::new("/") else {
            return false;
        };
        if route
            .add_defaults(&php_array!["_query" => php_array!["probe" => "1"]])
            .is_err()
        {
            return false;
        }
        routes.add("route", route, 0);
        UrlGenerator::new(routes, RequestContext::default(), None, None)
            .generate(b"route", PhpArray::new(), ReferenceType::AbsolutePath)
            .is_ok_and(|url| url.as_bytes() == b"/?probe=1")
    })
}
