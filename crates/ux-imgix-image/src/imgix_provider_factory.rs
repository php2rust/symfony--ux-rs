//! `ImgixProviderFactory`: the `imgix://` scheme.
//!
//! Upstream: symfony/ux-imgix-image src/ImgixProviderFactory.php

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

use crate::imgix_provider::ImgixProvider;

/// `final class ImgixProviderFactory`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImgixProviderFactory;

impl ImgixProviderFactory {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\Imgix\\ImgixProviderFactory";
}

impl AbstractProviderFactory for ImgixProviderFactory {
    fn get_supported_schemes(&self) -> Vec<String> {
        vec!["imgix".to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), OptionsResolverError> {
        resolver
            .set_defined("sign_key")?
            .set_allowed_types("sign_key", "string")?
            .set_allowed_values(
                "sign_key",
                AllowedValue::closure(|value| {
                    Ok(!matches!(value, Value::String(s) if s.as_bytes().is_empty()))
                }),
            )?;
        Ok(())
    }
}

impl ProviderFactoryInterface for ImgixProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error> {
        let options = self.resolve_options(dsn)?;

        let Some(host) = dsn.host() else {
            return Err(Error::new(
                ErrorClass::IncompleteDsn,
                "The imgix image provider requires a source domain, e.g. \"imgix://my-source.imgix.net\".",
            ));
        };

        let sign_key = options
            .get(&Key::from("sign_key"))
            .and_then(Value::to_php_string)
            .map(|key| String::from_utf8_lossy(key.as_bytes()).into_owned());
        Ok(Arc::new(ImgixProvider::new(host, sign_key)))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        self.supports_scheme(dsn)
    }
}
