//! `IpxProviderFactory`: the `ipx://` scheme.
//!
//! Upstream: symfony/ux-ipx-image src/IpxProviderFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::Error as OptionsResolverError;
use symfony_ux_image::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, SharedProvider,
};
use symfony_ux_image::{Error, ErrorClass};

use crate::ipx_provider::IpxProvider;

/// `final class IpxProviderFactory`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IpxProviderFactory;

impl IpxProviderFactory {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\Ipx\\IpxProviderFactory";
}

/// `$options[$name] ?? null`, as a string.
fn string_option(options: &PhpArray, name: &str) -> Option<String> {
    options
        .get(&Key::from(name))
        .and_then(Value::to_php_string)
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
}

impl AbstractProviderFactory for IpxProviderFactory {
    fn get_supported_schemes(&self) -> Vec<String> {
        vec!["ipx".to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), OptionsResolverError> {
        resolver
            .set_default("secure", "true")?
            .set_allowed_values("secure", PhpArray::list(["true", "false"].map(Value::from)))?;
        Ok(())
    }
}

impl ProviderFactoryInterface for IpxProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error> {
        let options = self.resolve_options(dsn)?;

        let Some(host) = dsn.host() else {
            return Err(Error::new(
                ErrorClass::IncompleteDsn,
                "The IPX image provider requires a host, e.g. \"ipx://images.example.com\".",
            ));
        };

        let secure = string_option(&options, "secure").as_deref() == Some("true");
        Ok(Arc::new(IpxProvider::new(
            host,
            dsn.port(),
            dsn.path().unwrap_or_default(),
            secure,
        )))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        self.supports_scheme(dsn)
    }
}
