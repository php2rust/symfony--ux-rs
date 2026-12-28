//! The package's `config` directory: the PHP files the bundle imports.
//!
//! Upstream: none

mod debug;
mod routes;
mod services;

use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;
use symfony_routing::loader::php_file_loader::PhpFile as RoutesFile;

/// Where the files are, under `vendor://`.
pub const CONFIG_DIR: &str = "symfony/ux-native/config";

/// The files, by path, with the Rust ports of what they do.
#[must_use]
pub fn php_files() -> Vec<(String, PhpFile)> {
    php_files_in(
        &embedded::embed(&format!("{CONFIG_DIR}/services.php"), b""),
        &embedded::embed(&format!("{CONFIG_DIR}/debug.php"), b""),
    )
}

/// The files at `services` and `debug` (the package installed
/// elsewhere, as a test kernel imports them from the package's checkout).
#[must_use]
pub fn php_files_in(services: &str, debug: &str) -> Vec<(String, PhpFile)> {
    vec![
        (
            services.to_owned(),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                services::configure(&arguments.configurator)
            })),
        ),
        (
            debug.to_owned(),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                debug::configure(&arguments.configurator)
            })),
        ),
    ]
}

/// The route file, embedded, with its Rust port, for the routing
/// `PhpFileLoader::register()`.
#[must_use]
pub fn routing_php_files() -> Vec<(String, RoutesFile)> {
    vec![(
        embedded::embed(&format!("{CONFIG_DIR}/routes.php"), b""),
        routes_php(),
    )]
}

/// The port of `config/routes.php`.
#[must_use]
pub fn routes_php() -> RoutesFile {
    RoutesFile::callable(routes::configure)
}
