//! `LiveComponentBundle`'s route file.
//!
//! `config/routes.php` is embedded under [`CONFIG_DIR`] (see
//! [`symfony_finder::embedded`]) and its Rust port is what the routing
//! `PhpFileLoader` that loads it runs.
//!
//! Upstream: none

mod routes;

use symfony_finder::embedded;
use symfony_routing::loader::php_file_loader::PhpFile;

/// `vendor/symfony/ux-live-component/config`, relative to the embedded
/// vendor directory.
pub const CONFIG_DIR: &str = "symfony/ux-live-component/config";

/// The route file, embedded, with its Rust port: the file's URL
/// (`vendor://symfony/ux-live-component/config/routes.php`) and its port,
/// for the routing `PhpFileLoader::register()`.
pub fn routing_php_files() -> Vec<(String, PhpFile)> {
    vec![(
        embedded::embed(&format!("{CONFIG_DIR}/routes.php"), b""),
        PhpFile::callable(routes::configure),
    )]
}
