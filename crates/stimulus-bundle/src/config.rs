//! `StimulusBundle`'s service file.
//!
//! `config/services.php` is embedded under [`CONFIG_DIR`] (see
//! [`symfony_finder::embedded`]) and its Rust port is what the
//! `PhpFileLoader` that loads it runs.
//!
//! Upstream: none

mod services;

use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

/// `vendor/symfony/stimulus-bundle/config`, relative to the embedded
/// vendor directory.
pub const CONFIG_DIR: &str = "symfony/stimulus-bundle/config";

/// The service file, embedded, with its Rust port: the file's URL
/// (`vendor://symfony/stimulus-bundle/config/services.php`) and its port,
/// for `PhpFileLoader::register()`.
pub fn php_files() -> Vec<(String, PhpFile)> {
    vec![(
        embedded::embed(&format!("{CONFIG_DIR}/services.php"), b""),
        PhpFile::callable(ConfigCallable::new(|arguments| {
            services::configure(&arguments.configurator)
        })),
    )]
}
