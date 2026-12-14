//! Port of `Symfony\UX\Inspector\Routing\InspectorRouteLoader`: declares
//! the route serving the inspector script, and only when it is enabled.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-inspector src/Routing/InspectorRouteLoader.php

use php_value::{Value, php_array};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use crate::controller::inspector_controller::CLASS as INSPECTOR_CONTROLLER;
use crate::error::Error;
use crate::event_listener::inject_inspector_listener::SCRIPT_ROUTE;

/// `InspectorRouteLoader::class`.
pub const CLASS: &str = "Symfony\\UX\\Inspector\\Routing\\InspectorRouteLoader";

/// `final class InspectorRouteLoader`.
#[derive(Debug, Clone, Copy)]
pub struct InspectorRouteLoader {
    enabled: bool,
}

impl InspectorRouteLoader {
    /// `new InspectorRouteLoader($enabled)`.
    #[must_use]
    pub const fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    /// `__invoke()`.
    ///
    /// # Errors
    ///
    /// The route's errors (none for this path).
    pub fn invoke(self) -> Result<RouteCollection, Error> {
        let mut routes = RouteCollection::new();
        if self.enabled {
            let mut route = Route::new("/_ux/inspector.js")?;
            route.set_defaults(&php_array![
                "_controller" => INSPECTOR_CONTROLLER,
                "_stateless" => Value::Bool(true),
            ])?;
            route.set_methods(["GET", "HEAD"]);
            routes.add(SCRIPT_ROUTE, route, 0);
        }

        Ok(routes)
    }
}
