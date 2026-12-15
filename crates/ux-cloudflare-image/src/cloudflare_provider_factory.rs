//! `CloudflareProviderFactory`: the `cloudflare://` scheme.
//!
//! Upstream: symfony/ux-cloudflare-image src/CloudflareProviderFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use symfony_ux_image::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, SharedProvider,
};
use symfony_ux_image::{Error, ErrorClass};

use crate::cloudflare_provider::CloudflareProvider;

/// `final class CloudflareProviderFactory`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CloudflareProviderFactory;

impl CloudflareProviderFactory {
    /// The PHP class name.
    pub const CLASS: &'static str =
        "Symfony\\UX\\Image\\Bridge\\Cloudflare\\CloudflareProviderFactory";
}

impl AbstractProviderFactory for CloudflareProviderFactory {
    fn get_supported_schemes(&self) -> Vec<String> {
        vec!["cloudflare".to_owned()]
    }
}

impl ProviderFactoryInterface for CloudflareProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error> {
        self.resolve_options(dsn)?;

        let Some(host) = dsn.host() else {
            return Err(Error::new(
                ErrorClass::IncompleteDsn,
                "The Cloudflare image provider requires a host, e.g. \"cloudflare://cdn.example.com\".",
            ));
        };

        Ok(Arc::new(CloudflareProvider::new(host)))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        self.supports_scheme(dsn)
    }
}
