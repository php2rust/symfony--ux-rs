//! `TwigComponentBundle`'s service files.
//!
//! `config/debug.php` and `config/cache.php` are are embedded under [`CONFIG_DIR`] (see
//! [`symfony_finder::embedded`]) and their Rust ports are what the
//! `PhpFileLoader` that loads them runs.
//!
//! Upstream: none

mod cache;
mod debug;

use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

/// `vendor/symfony/ux-twig-component/config`, relative to the embedded
/// vendor directory.
pub const CONFIG_DIR: &str = "symfony/ux-twig-component/config";

/// The service files, embedded, with their Rust ports: each file's URL
/// (`vendor://symfony/ux-twig-component/config/<file>`) and its port, for
/// `PhpFileLoader::register()`.
pub fn php_files() -> Vec<(String, PhpFile)> {
    vec![
        (
            embedded::embed(&format!("{CONFIG_DIR}/cache.php"), b""),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                cache::configure(&arguments.configurator)
            })),
        ),
        (
            embedded::embed(&format!("{CONFIG_DIR}/debug.php"), b""),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                debug::configure(&arguments.configurator)
            })),
        ),
    ]
}
