//! The package's `config/` files.
//!
//! Upstream: none

pub mod routes;
mod services;

pub use routes::{ROUTES_PHP, routes_php};
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

/// `config/services.php`, relative to the embedded vendor directory.
pub const SERVICES_PHP: &str = "symfony/ux-upload/config/services.php";

/// The port of `config/services.php`, for the `import()` of the bundle.
#[must_use]
pub fn services_php() -> PhpFile {
    embedded::embed(SERVICES_PHP, b"");
    PhpFile::callable(ConfigCallable::new(|arguments| {
        services::configure(&arguments.configurator)
    }))
}
