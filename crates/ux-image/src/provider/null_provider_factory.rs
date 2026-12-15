//! `NullProviderFactory`: the `null://` scheme.
//!
//! Upstream: symfony/ux-image src/Provider/NullProviderFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "providers, factories and renderers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use crate::exception::Error;
use crate::provider::abstract_provider_factory::AbstractProviderFactory;
use crate::provider::dsn::Dsn;
use crate::provider::null_provider::NullProvider;
use crate::provider::provider_factory_interface::ProviderFactoryInterface;
use crate::provider::provider_interface::SharedProvider;

/// `final class NullProviderFactory`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NullProviderFactory;

impl NullProviderFactory {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Provider\\NullProviderFactory";
}

impl AbstractProviderFactory for NullProviderFactory {
    fn get_supported_schemes(&self) -> Vec<String> {
        vec!["null".to_owned()]
    }
}

impl ProviderFactoryInterface for NullProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error> {
        self.resolve_options(dsn)?;
        Ok(Arc::new(NullProvider))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        self.supports_scheme(dsn)
    }
}
