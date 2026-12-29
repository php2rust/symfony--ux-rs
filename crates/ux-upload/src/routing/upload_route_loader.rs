//! Port of `UploadRouteLoader`: the routes of the upload endpoints.
//!
//! Upstream: symfony/ux-upload src/Routing/UploadRouteLoader.php

use php_value::php_array;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use crate::controller::upload_controller::CLASS as UPLOAD_CONTROLLER;
use crate::exception::Result;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\Routing\\UploadRouteLoader";

/// Name, path, method of the controller, HTTP methods.
const ROUTES: [(&str, &str, &str, &[&str]); 5] = [
    ("ux_upload_direct", "/", "direct", &["POST"]),
    ("ux_upload_init", "/init", "init", &["POST"]),
    ("ux_upload_resume", "/resume", "resume", &["POST"]),
    ("ux_upload_remove", "/remove", "remove", &["DELETE"]),
    (
        "ux_upload_handle",
        "/{uploadId}",
        "handle",
        &["GET", "POST", "PUT", "DELETE"],
    ),
];

/// `UploadRouteLoader`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UploadRouteLoader;

impl UploadRouteLoader {
    /// `__invoke()`.
    ///
    /// # Errors
    ///
    /// None for these paths.
    #[expect(clippy::unused_self, reason = "the service is an object, as in PHP")]
    pub fn invoke(self) -> Result<RouteCollection> {
        let mut routes = RouteCollection::new();
        for (name, path, method, http_methods) in ROUTES {
            let mut route = Route::new(path)?;
            route.set_defaults(&php_array! {
                "_controller" => format!("{UPLOAD_CONTROLLER}::{method}"),
            })?;
            route.set_methods(http_methods.iter().copied());
            routes.add(name, route, 0);
        }
        Ok(routes)
    }
}
