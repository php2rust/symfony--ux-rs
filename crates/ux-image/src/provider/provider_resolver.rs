//! `ProviderResolver`: picks the factory that supports a DSN and makes the
//! provider.
//!
//! Upstream: symfony/ux-image src/Provider/ProviderResolver.php

use crate::exception::Error;
use crate::provider::dsn::Dsn;
use crate::provider::provider_factory_interface::SharedProviderFactory;
use crate::provider::provider_interface::SharedProvider;

/// `final class ProviderResolver`.
#[derive(Debug, Clone, Default)]
pub struct ProviderResolver {
    factories: Vec<SharedProviderFactory>,
}

impl ProviderResolver {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Provider\\ProviderResolver";

    /// `new ProviderResolver($factories)`.
    pub const fn new(factories: Vec<SharedProviderFactory>) -> Self {
        Self { factories }
    }

    /// `fromString($dsn)`.
    #[expect(
        clippy::wrong_self_convention,
        reason = "PHP's fromString() is an instance method of the resolver service"
    )]
    pub fn from_string(&self, dsn: Option<&str>) -> Result<SharedProvider, Error> {
        // A "%env(default::UX_IMAGE_DSN)%" provider resolves to null at runtime, long after the bundle applied its compile-time default.
        let parsed = Dsn::new(
            dsn.filter(|dsn| !dsn.is_empty() && *dsn != "0")
                .unwrap_or("null://null"),
        )?;
        for factory in &self.factories {
            if factory.supports(&parsed) {
                return factory.create(&parsed);
            }
        }
        Err(Error::unsupported_scheme(&parsed, None))
    }
}
