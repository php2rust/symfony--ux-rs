//! The package's `config` directory: the PHP file `TurboExtension`
//! loads.
//!
//! `config/services.php` is embedded under [`CONFIG_DIR`] (see
//! [`symfony_finder::embedded`]) and its Rust port is what the
//! `PhpFileLoader` that loads it runs.
//!
//! Upstream: none

mod services;

use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

/// `vendor/symfony/ux-turbo/config`, relative to the embedded vendor
/// directory.
pub const CONFIG_DIR: &str = "symfony/ux-turbo/config";

/// The service file, embedded, with its Rust port, for
/// `PhpFileLoader::register()`.
#[must_use]
pub fn php_files() -> Vec<(String, PhpFile)> {
    vec![(
        embedded::embed(&format!("{CONFIG_DIR}/services.php"), b""),
        PhpFile::callable(ConfigCallable::new(|arguments| {
            services::configure(&arguments.configurator)
        })),
    )]
}
