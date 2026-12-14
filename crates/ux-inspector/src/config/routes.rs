//! Port of `config/routes.php`: imports the routes of the
//! `InspectorRouteLoader` service.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-inspector config/routes.php

use php_value::Value;
use symfony_routing::loader::php_file_loader::PhpFile;

use crate::routing::inspector_route_loader::CLASS as INSPECTOR_ROUTE_LOADER;

/// The file's path in the embedded vendor directory.
pub const ROUTES_PHP: &str = "symfony/ux-inspector/config/routes.php";

/// The port of `config/routes.php`.
#[must_use]
pub fn routes_php() -> PhpFile {
    PhpFile::callable(|routes| {
        routes.import(INSPECTOR_ROUTE_LOADER, Some("service"), false, &Value::Null)?;
        Ok(())
    })
}
