//! Port of `Symfony\UX\Map\Renderer\Dsn`: a renderer DSN such as
//! `google://API_KEY@default?option=value`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Renderer/Dsn.php

use php_value::url::{parse_url, rawurldecode};
use php_value::vars::parse_str;
use php_value::{PhpArray, PhpString, Value};

use crate::args;
use crate::error::Error;

/// `final class Dsn`.
#[derive(Debug, Clone, PartialEq)]
pub struct Dsn {
    scheme: PhpString,
    host: PhpString,
    user: Option<PhpString>,
    options: PhpArray,
    original: PhpString,
}

impl Dsn {
    /// `new Dsn($dsn)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when `parse_url()` fails, or the DSN has
    /// no scheme or no host.
    pub fn new(dsn: impl Into<PhpString>) -> Result<Self, Error> {
        let original = dsn.into();

        let Some(params) = parse_url(original.as_bytes()) else {
            return Err(Error::invalid_argument("The map renderer DSN is invalid."));
        };

        let Some(scheme) = params.scheme else {
            return Err(Error::invalid_argument(
                "The map renderer DSN must contain a scheme.",
            ));
        };

        let Some(host) = params.host else {
            return Err(Error::invalid_argument(
                "The map renderer DSN must contain a host (use \"default\" by default).",
            ));
        };

        let user = params
            .user
            .filter(|user| !user.is_empty())
            .map(|user| PhpString::from(rawurldecode(&user)));

        let options = parse_str(params.query.as_deref().unwrap_or_default());

        Ok(Self {
            scheme: PhpString::from(scheme),
            host: PhpString::from(host),
            user,
            options,
            original,
        })
    }

    /// `getScheme()`.
    #[must_use]
    pub const fn get_scheme(&self) -> &PhpString {
        &self.scheme
    }

    /// `getHost()`.
    #[must_use]
    pub const fn get_host(&self) -> &PhpString {
        &self.host
    }

    /// `getUser()`.
    #[must_use]
    pub const fn get_user(&self) -> Option<&PhpString> {
        self.user.as_ref()
    }

    /// `getOption($key, $default)`: `$this->options[$key] ?? $default`.
    #[must_use]
    pub fn get_option(&self, key: &str, default: Value) -> Value {
        match args::get(&self.options, key) {
            Value::Null => default,
            value => value,
        }
    }

    /// `getOptions()`.
    #[must_use]
    pub const fn get_options(&self) -> &PhpArray {
        &self.options
    }

    /// `getOriginalDsn()`.
    #[must_use]
    pub const fn get_original_dsn(&self) -> &PhpString {
        &self.original
    }
}
