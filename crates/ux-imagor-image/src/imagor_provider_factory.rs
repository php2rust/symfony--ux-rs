//! `ImagorProviderFactory`: the `imagor://` scheme.
//!
//! Upstream: symfony/ux-imagor-image src/ImagorProviderFactory.php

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

use crate::imagor_provider::{ImagorProvider, Signer};

/// `final class ImagorProviderFactory`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImagorProviderFactory;

impl ImagorProviderFactory {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Bridge\\Imagor\\ImagorProviderFactory";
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

/// The allowed `sign_truncate`: 0, or 17 to 88 characters of the signature.
fn is_valid_sign_truncate(value: &Value) -> bool {
    let Value::String(value) = value else {
        return false;
    };
    let value = value.as_bytes();
    value == b"0"
        || (value.iter().all(u8::is_ascii_digit)
            && str::from_utf8(value)
                .ok()
                .and_then(|value| value.parse().ok())
                .is_some_and(|value: u64| (17..=88).contains(&value)))
}

/// `$options[$name] ?? null`, as a string.
fn string_option(options: &PhpArray, name: &str) -> Option<String> {
    options
        .get(&Key::from(name))
        .and_then(Value::to_php_string)
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
}

impl AbstractProviderFactory for ImagorProviderFactory {
    fn get_supported_schemes(&self) -> Vec<String> {
        vec!["imagor".to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), OptionsResolverError> {
        resolver
            .set_default("secure", "true")?
            .set_allowed_values("secure", PhpArray::list(["true", "false"].map(Value::from)))?
            .set_defined("origin")?
            .set_allowed_types("origin", "string")?
            .set_allowed_values(
                "origin",
                AllowedValue::closure(|value| Ok(is_valid_origin(value))),
            )?
            .set_defined("sign_key")?
            .set_allowed_types("sign_key", "string")?
            .set_allowed_values(
                "sign_key",
                AllowedValue::closure(|value| {
                    Ok(!matches!(value, Value::String(s) if s.as_bytes().is_empty()))
                }),
            )?
            .set_default("signer", "sha1")?
            .set_allowed_values(
                "signer",
                PhpArray::list(["sha1", "sha256", "sha512"].map(Value::from)),
            )?
            // Imagor reads a path segment as a signature only from 17 characters; 88 is a whole SHA-512 one
            .set_default("sign_truncate", "0")?
            .set_allowed_values(
                "sign_truncate",
                AllowedValue::closure(|value| Ok(is_valid_sign_truncate(value))),
            )?;
        Ok(())
    }
}

impl ProviderFactoryInterface for ImagorProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error> {
        let options = self.resolve_options(dsn)?;

        let Some(host) = dsn.host() else {
            return Err(Error::new(
                ErrorClass::IncompleteDsn,
                "The Imagor image provider requires a host, e.g. \"imagor://images.example.com\".",
            ));
        };

        let option = |name| string_option(&options, name);
        let scheme = match option("secure").as_deref() {
            Some("true") => "https",
            _ => "http",
        };
        let port = dsn
            .port()
            .map_or_else(String::new, |port| format!(":{port}"));
        let endpoint = format!("{scheme}://{host}{port}{}", dsn.path().unwrap_or_default());

        let signer = option("signer")
            .and_then(|signer| Signer::from_name(&signer))
            .unwrap_or_default();
        let sign_truncate = option("sign_truncate")
            .and_then(|truncate| truncate.parse().ok())
            .unwrap_or(0);
        Ok(Arc::new(
            ImagorProvider::new(endpoint, option("sign_key"), option("origin").as_deref())
                .with_signer(signer, sign_truncate),
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        self.supports_scheme(dsn)
    }
}
