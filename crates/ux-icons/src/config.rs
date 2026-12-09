//! `UXIconsBundle`'s service files.
//!
//! `config/services.php`, `config/twig_component.php` and
//! `config/asset_mapper.php` are embedded under [`CONFIG_DIR`] (see
//! [`symfony_finder::embedded`]) and their Rust ports are what the
//! `PhpFileLoader` that loads them runs.
//!
//! Upstream: none

mod asset_mapper;
mod services;
mod twig_component;

use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

/// `vendor/symfony/ux-icons/config`, relative to the embedded vendor
/// directory.
pub const CONFIG_DIR: &str = "symfony/ux-icons/config";

/// The service files, embedded, with their Rust ports: each file's URL
/// (`vendor://symfony/ux-icons/config/<file>`) and its port, for
/// `PhpFileLoader::register()`.
pub fn php_files() -> Vec<(String, PhpFile)> {
    vec![
        (
            embedded::embed(&format!("{CONFIG_DIR}/asset_mapper.php"), b""),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                asset_mapper::configure(&arguments.configurator)
            })),
        ),
        (
            embedded::embed(&format!("{CONFIG_DIR}/services.php"), b""),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                services::configure(&arguments.configurator)
            })),
        ),
        (
            embedded::embed(&format!("{CONFIG_DIR}/twig_component.php"), b""),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                twig_component::configure(&arguments.configurator)
            })),
        ),
    ]
}
