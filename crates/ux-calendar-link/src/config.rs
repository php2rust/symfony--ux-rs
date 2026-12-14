//! `UXCalendarLinkBundle`'s service file.
//!
//! `config/services.php` is embedded under [`SERVICES_PHP`] (see
//! [`symfony_finder::embedded`]) and its Rust port is what the bundle's
//! `$container->import()` runs.
//!
//! Upstream: none

mod services;

use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

/// `vendor/symfony/ux-calendar-link/config/services.php`, relative to
/// the embedded vendor directory.
pub const SERVICES_PHP: &str = "symfony/ux-calendar-link/config/services.php";

/// The service file's Rust port, for the bundle's `php_files()`; the
/// file is embedded.
pub fn services_php() -> PhpFile {
    embedded::embed(SERVICES_PHP, b"");
    PhpFile::callable(ConfigCallable::new(|arguments| {
        services::configure(&arguments.configurator)
    }))
}
