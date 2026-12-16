//! The `Symfony\Bundle\SecurityBundle\Security` service the
//! autocompleters' `isGranted()` take: the PHP value (for closures, such
//! as a form type's `security` option) and the Rust helper.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the container shares its services (Arc)"
)]

use std::sync::Arc;

use php_value::{Thrown, Value};
use symfony_http_kernel::exception::to_thrown;
use symfony_security_bundle::Security;
use symfony_security_bundle::services::object::ServiceObject;

/// The `security.helper` service.
#[derive(Debug, Clone)]
pub struct SecurityHelper {
    value: Value,
    security: Arc<Security>,
}

impl SecurityHelper {
    /// The helper `security` with its PHP value `value`.
    #[must_use]
    pub const fn new(value: Value, security: Arc<Security>) -> Self {
        Self { value, security }
    }

    /// The helper a service value holds; `None` for another value.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        ServiceObject::<Security>::of(value).map(|security| Self {
            value: value.clone(),
            security,
        })
    }

    /// The service as a PHP value.
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.value
    }

    /// The Rust helper.
    #[must_use]
    pub const fn security(&self) -> &Arc<Security> {
        &self.security
    }

    /// `$security->isGranted($attribute, $subject)`.
    ///
    /// # Errors
    ///
    /// What the authorization checker throws.
    pub fn is_granted(&self, attribute: &Value, subject: &Value) -> Result<bool, Thrown> {
        self.security
            .is_granted_with(attribute, subject, None)
            .map_err(|e| to_thrown(e.as_ref()))
    }
}
