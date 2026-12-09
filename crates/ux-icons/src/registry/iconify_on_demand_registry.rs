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

    /// The Iconify service.
    pub const fn iconify(&self) -> &Iconify<K, C> {
        &self.iconify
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

        let prefix = self
            .prefix_aliases
            .get(*prefix)
            .map_or(*prefix, String::as_str);
        self.iconify.fetch_icon(prefix, icon)
    }
}
