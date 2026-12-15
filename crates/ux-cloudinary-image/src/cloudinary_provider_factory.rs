//! `CloudinaryProviderFactory`: the `cloudinary://` scheme.
//!
//! Upstream: symfony/ux-cloudinary-image src/CloudinaryProviderFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::url::parse_url;
use php_value::{Key, PhpArray, Value};
use symfony_options_resolver::exception::Error as OptionsResolverError;
use symfony_options_resolver::{AllowedValue, OptionsResolver};
use symfony_ux_image::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, SharedProvider,
};
use symfony_ux_image::{Error, ErrorClass};

use crate::cloudinary_provider::CloudinaryProvider;

/// `final class CloudinaryProviderFactory`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CloudinaryProviderFactory;

impl CloudinaryProviderFactory {
    /// The PHP class name.
    pub const CLASS: &'static str =
        "Symfony\\UX\\Image\\Bridge\\Cloudinary\\CloudinaryProviderFactory";
}

/// The allowed `origin`: an absolute http(s) URL, without a query string
/// or a fragment.
fn is_valid_origin(origin: &Value) -> bool {
    let Value::String(origin) = origin else {
        return false;
    };
    parse_url(origin.as_bytes()).is_some_and(|parts| {
        matches!(parts.scheme.as_deref(), Some(b"http" | b"https"))
            && parts.host.is_some()
            && parts.query.is_none()
            && parts.fragment.is_none()
    })
}

/// `$options[$name] ?? null`, as a string.
fn string_option(options: &PhpArray, name: &str) -> Option<String> {
    options
        .get(&Key::from(name))
        .and_then(Value::to_php_string)
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
}

impl AbstractProviderFactory for CloudinaryProviderFactory {
    fn get_supported_schemes(&self) -> Vec<String> {
        vec!["cloudinary".to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), OptionsResolverError> {
        resolver
            .set_defined("origin")?
            .set_allowed_types("origin", "string")?
            .set_allowed_values(
                "origin",
                AllowedValue::closure(|value| Ok(is_valid_origin(value))),
            )?
            .set_defined("api_secret")?
            .set_allowed_types("api_secret", "string")?
            .set_allowed_values(
                "api_secret",
                AllowedValue::closure(|value| {
                    Ok(!matches!(value, Value::String(s) if s.as_bytes().is_empty()))
                }),
            )?;
        Ok(())
    }
}

impl ProviderFactoryInterface for CloudinaryProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error> {
        let options = self.resolve_options(dsn)?;

        let Some(cloud_name) = dsn.host() else {
            return Err(Error::new(
                ErrorClass::IncompleteDsn,
                "The Cloudinary image provider requires a cloud name, e.g. \"cloudinary://my-cloud\".",
            ));
        };

        let origin = string_option(&options, "origin");
        Ok(Arc::new(CloudinaryProvider::new(
            cloud_name,
            origin.as_deref(),
            string_option(&options, "api_secret"),
        )))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        self.supports_scheme(dsn)
    }
}
