//! `KeyCdnProviderFactory`: the `keycdn://` scheme.
//!
//! Upstream: symfony/ux-keycdn-image src/KeyCdnProviderFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Key, Value};
use symfony_options_resolver::exception::Error as OptionsResolverError;
use symfony_options_resolver::{AllowedValue, OptionsResolver};
use symfony_ux_image::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, SharedProvider,
};
use symfony_ux_image::{Error, ErrorClass};

use crate::key_cdn_provider::KeyCdnProvider;

/// `final class KeyCdnProviderFactory`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyCdnProviderFactory;

impl KeyCdnProviderFactory {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\KeyCdn\\KeyCdnProviderFactory";
}

impl AbstractProviderFactory for KeyCdnProviderFactory {
    fn get_supported_schemes(&self) -> Vec<String> {
        vec!["keycdn".to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), OptionsResolverError> {
        resolver
            .set_defined("secure_token")?
            .set_allowed_types("secure_token", "string")?
            .set_allowed_values(
                "secure_token",
                AllowedValue::closure(|value| {
                    Ok(!matches!(value, Value::String(s) if s.as_bytes().is_empty()))
                }),
            )?;
        Ok(())
    }
}

impl ProviderFactoryInterface for KeyCdnProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error> {
        let options = self.resolve_options(dsn)?;

        let Some(host) = dsn.host() else {
            return Err(Error::new(
                ErrorClass::IncompleteDsn,
                "The KeyCDN image provider requires a host, e.g. \"keycdn://myzone.kxcdn.com\".",
            ));
        };

        let secure_token = options
            .get(&Key::from("secure_token"))
            .and_then(Value::to_php_string)
            .map(|key| String::from_utf8_lossy(key.as_bytes()).into_owned());
        Ok(Arc::new(KeyCdnProvider::new(host, secure_token)))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        self.supports_scheme(dsn)
    }
}
