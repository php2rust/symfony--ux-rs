//! The `router` service as the `UrlGeneratorInterface` the form types
//! and the controller take.
//!
//! Upstream: none

use php_value::{PhpArray, Thrown, Value};
use symfony_routing::dependency_injection::router_object::RouterObject;
use symfony_routing::url_generator::ReferenceType;

/// A `UrlGeneratorInterface` service value (the `router`).
#[derive(Debug, Clone)]
pub struct UrlGenerator {
    router: Value,
}

impl UrlGenerator {
    /// The URL generator `router`.
    #[must_use]
    pub const fn new(router: Value) -> Self {
        Self { router }
    }

    /// The service value.
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.router
    }

    /// `generate($name, $parameters)`: the absolute path.
    ///
    /// # Errors
    ///
    /// What the router throws.
    pub fn generate(&self, name: &str, parameters: PhpArray) -> Result<String, Thrown> {
        let Some(router) = RouterObject::of(&self.router) else {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::generate()",
                    self.router.debug_type()
                ),
                0,
            ));
        };
        let url = router
            .lock()
            .generate(name.as_bytes(), parameters, ReferenceType::AbsolutePath)
            .map_err(|e| {
                Thrown::new(
                    e.class(),
                    String::from_utf8_lossy(e.message()).into_owned(),
                    0,
                )
            })?;
        Ok(url.to_string_lossy().into_owned())
    }
}
