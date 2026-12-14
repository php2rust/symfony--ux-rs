//! The package's `config` directory: the PHP files the bundle imports.
//!
//! Upstream: none

mod services;
mod twig;

use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

/// Where the files are, under `vendor://`.
pub const CONFIG_DIR: &str = "symfony/ux-pagination/config";

/// The files, by path, with the Rust ports of what they do.
#[must_use]
pub fn php_files() -> Vec<(String, PhpFile)> {
    vec![
        (
            embedded::embed(&format!("{CONFIG_DIR}/services.php"), b""),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                services::configure(&arguments.configurator)
            })),
        ),
        (
            embedded::embed(&format!("{CONFIG_DIR}/twig.php"), b""),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                twig::configure(&arguments.configurator)
            })),
        ),
    ]
}
