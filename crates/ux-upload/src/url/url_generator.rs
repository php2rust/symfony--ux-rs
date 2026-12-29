//! The part of symfony/routing's `UrlGeneratorInterface` that the package
//! calls, and the `router` service as one.
//!
//! Upstream: none

use php_value::{PhpArray, Thrown, Value};
use symfony_routing::dependency_injection::router_object::RouterObject;
use symfony_routing::url_generator::ReferenceType;

use crate::exception::Result;

/// `UrlGeneratorInterface`.
pub trait UrlGenerator: Send + Sync {
    /// `generate($name, $parameters, $referenceType)`.
    ///
    /// # Errors
    ///
    /// What the router throws.
    fn generate(
        &self,
        name: &str,
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<String>;
}

/// A `router` service.
#[derive(Debug, Clone)]
pub struct RouterUrlGenerator {
    router: Value,
}

impl RouterUrlGenerator {
    /// The URL generator `router`.
    #[must_use]
    pub const fn new(router: Value) -> Self {
        Self { router }
    }
}

impl UrlGenerator for RouterUrlGenerator {
    fn generate(
        &self,
        name: &str,
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<String> {
        let Some(router) = RouterObject::of(&self.router) else {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::generate()",
                    self.router.debug_type()
                ),
                0,
            )
            .into());
        };
        let url = router
            .lock()
            .generate(name.as_bytes(), parameters, reference_type)
            .map_err(|error| Thrown::new(error.class(), error.message().to_vec(), 0))?;
        Ok(url.to_string_lossy().into_owned())
    }
}
