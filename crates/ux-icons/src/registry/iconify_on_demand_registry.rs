//! Port of `Symfony\UX\Icons\Registry\IconifyOnDemandRegistry`
//! (internal): the icons of iconify.design, fetched when asked for.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/Registry/IconifyOnDemandRegistry.php

use std::collections::HashMap;

use symfony_cache_contracts::CacheInterface;
use symfony_http_client::HttpClientInterface;

use crate::exception::{Error, IconNotFoundException};
use crate::icon::Icon;
use crate::icon_registry_interface::IconRegistryInterface;
use crate::iconify::Iconify;

/// `final class IconifyOnDemandRegistry`.
///
/// Upstream also turns an `HttpClientNotInstalledException` into an
/// `IconNotFoundException`; here the HTTP client is always installed.
pub struct IconifyOnDemandRegistry<K, C> {
    iconify: Iconify<K, C>,
    prefix_aliases: HashMap<String, String>,
}

impl<K: CacheInterface, C: HttpClientInterface> IconifyOnDemandRegistry<K, C> {
    /// `new IconifyOnDemandRegistry($iconify, $prefixAliases)`.
    pub const fn new(iconify: Iconify<K, C>, prefix_aliases: HashMap<String, String>) -> Self {
        Self {
            iconify,
            prefix_aliases,
        }
    }

    /// `prefetch($names)`: starts the requests of the icons, which then run
    /// concurrently. A name that is no `prefix:name` is skipped.
    ///
    /// # Errors
    ///
    /// As [`Iconify::prefetch_icon`].
    pub fn prefetch(&self, names: &[String]) -> Result<(), Error> {
        for name in names {
            let parts: Vec<&str> = name.split(':').collect();
            let [prefix, icon] = parts[..] else {
                continue;
            };
            self.iconify.prefetch_icon(self.prefix(prefix), icon)?;
        }

        Ok(())
    }

    /// `$this->prefixAliases[$prefix] ?? $prefix`.
    fn prefix<'a>(&'a self, prefix: &'a str) -> &'a str {
        self.prefix_aliases
            .get(prefix)
            .map_or(prefix, String::as_str)
    }

    /// The Iconify service.
    pub const fn iconify(&self) -> &Iconify<K, C> {
        &self.iconify
    }
}

/// `IconifyOnDemandRegistry::prefetch()`, for a warmer that takes any such
/// registry (its cache pool and HTTP client are type parameters).
pub trait PrefetchIcons: Send + Sync {
    /// [`IconifyOnDemandRegistry::prefetch`].
    ///
    /// # Errors
    ///
    /// As [`IconifyOnDemandRegistry::prefetch`].
    fn prefetch(&self, names: &[String]) -> Result<(), Error>;
}

impl<K: CacheInterface, C: HttpClientInterface> PrefetchIcons for IconifyOnDemandRegistry<K, C> {
    fn prefetch(&self, names: &[String]) -> Result<(), Error> {
        Self::prefetch(self, names)
    }
}

impl<T: PrefetchIcons + ?Sized> PrefetchIcons for &T {
    fn prefetch(&self, names: &[String]) -> Result<(), Error> {
        (**self).prefetch(names)
    }
}

impl<K: CacheInterface, C: HttpClientInterface> IconRegistryInterface
    for IconifyOnDemandRegistry<K, C>
{
    fn get(&self, name: &str) -> Result<Icon, Error> {
        let parts: Vec<&str> = name.split(':').collect();
        let [prefix, icon] = parts.as_slice() else {
            return Err(IconNotFoundException::new(format!(
                "The icon name \"{name}\" is not valid."
            ))
            .into());
        };

        self.iconify.fetch_icon(self.prefix(prefix), icon)
    }
}
