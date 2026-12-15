//! `ProviderFactoryInterface`: makes a provider from a DSN.
//!
//! Upstream: symfony/ux-image src/Provider/ProviderFactoryInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "providers, factories and renderers are shared services (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use crate::exception::Error;
use crate::provider::dsn::Dsn;
use crate::provider::provider_interface::SharedProvider;

/// `ProviderFactoryInterface::class`.
pub const PROVIDER_FACTORY_INTERFACE: &str =
    "Symfony\\UX\\Image\\Provider\\ProviderFactoryInterface";

/// `interface ProviderFactoryInterface`.
pub trait ProviderFactoryInterface: fmt::Debug + Send + Sync {
    /// `create()`.
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error>;

    /// `supports()`.
    fn supports(&self, dsn: &Dsn) -> bool;
}

/// A provider factory service.
pub type SharedProviderFactory = Arc<dyn ProviderFactoryInterface>;
