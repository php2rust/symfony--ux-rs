//! `Dsn`: the parsed `ux_image.provider` DSN.
//!
//! Upstream: symfony/ux-image src/Provider/Dsn.php

use std::fmt;

use php_value::url::parse_url;
use php_value::vars::parse_str;
use php_value::{Key, PhpArray, Value};

use crate::exception::Error;

/// `final class Dsn`.
#[derive(Clone, PartialEq)]
pub struct Dsn {
    scheme: String,
    host: Option<String>,
    port: Option<i64>,
    path: Option<String>,
    options: PhpArray,
    original: String,
}

/// The DSN is a `#[\SensitiveParameter]`: debug output leaves it out.
impl fmt::Debug for Dsn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dsn")
            .field("scheme", &self.scheme)
            .finish_non_exhaustive()
    }
}

impl Dsn {
    /// `new Dsn($dsn)`.
    pub fn new(dsn: &str) -> Result<Self, Error> {
        let Some(params) = parse_url(dsn.as_bytes()) else {
            return Err(Error::invalid_argument(
                "The image provider DSN is invalid.",
            ));
        };
        let Some(scheme) = params.scheme else {
            return Err(Error::invalid_argument(
                "The image provider DSN must contain a scheme.",
            ));
        };
        let text = |bytes: Option<Vec<u8>>| {
            bytes
                .filter(|bytes| !bytes.is_empty())
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        };
        Ok(Self {
            scheme: String::from_utf8_lossy(&scheme).into_owned(),
            host: text(params.host),
            port: params.port,
            path: text(params.path),
            options: parse_str(params.query.as_deref().unwrap_or_default()),
            original: dsn.to_owned(),
        })
    }

    /// `getScheme()`.
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// `getHost()`.
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// `getPort()`.
    pub const fn port(&self) -> Option<i64> {
        self.port
    }

    /// `getPath()`.
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// `getOption($key)`: `None` for a missing (or null) option.
    pub fn get_option(&self, key: &str) -> Option<&Value> {
        self.options
            .get(&Key::from(key))
            .filter(|value| !matches!(value, Value::Null))
    }

    /// `getOptions()`.
    pub const fn get_options(&self) -> &PhpArray {
        &self.options
    }

    /// `getOriginalDsn()`.
    pub fn original_dsn(&self) -> &str {
        &self.original
    }
}
