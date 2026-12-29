//! Port of `config/routes.php`: the routes of `UploadRouteLoader`.
//!
//! Upstream: symfony/ux-upload config/routes.php

use php_value::Value;
use symfony_routing::loader::php_file_loader::PhpFile;

use crate::routing::upload_route_loader::CLASS as UPLOAD_ROUTE_LOADER;

/// The file, relative to the embedded vendor directory.
pub const ROUTES_PHP: &str = "symfony/ux-upload/config/routes.php";

/// The port of `config/routes.php`.
#[must_use]
pub fn routes_php() -> PhpFile {
    PhpFile::callable(|routes| {
        routes.import(UPLOAD_ROUTE_LOADER, Some("service"), false, &Value::Null)?;
        Ok(())
    })
}
