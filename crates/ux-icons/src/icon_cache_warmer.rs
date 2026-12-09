//! Port of `Symfony\UX\Icons\IconCacheWarmer` (internal): fetches the
//! icons an application uses into the cache.
//!
//! symfony/http-kernel's `CacheWarmerInterface` is not ported in
//! symfony-rs yet, so its two methods are inherent methods here.
//!
//! Upstream: symfony/ux-icons src/IconCacheWarmer.php

use symfony_cache_contracts::CacheInterface;

use crate::exception::Error;
use crate::icon::Icon;
use crate::icon_finder_interface::IconFinderInterface;
use crate::icon_registry_interface::IconRegistryInterface;
use crate::registry::cache_icon_registry::CacheIconRegistry;

/// `IconCacheWarmer`.
pub struct IconCacheWarmer<R, C, F> {
    registry: CacheIconRegistry<R, C>,
    icons: F,
}

impl<R: IconRegistryInterface, C: CacheInterface, F: IconFinderInterface> IconCacheWarmer<R, C, F> {
    /// `new IconCacheWarmer($registry, $icons)`.
    pub const fn new(registry: CacheIconRegistry<R, C>, icons: F) -> Self {
        Self { registry, icons }
    }

    /// The registry.
    pub const fn registry(&self) -> &CacheIconRegistry<R, C> {
        &self.registry
    }

    /// `warm($onSuccess, $onFailure)`: fetches each icon again; an
    /// `IconNotFoundException` goes to `on_failure`.
    ///
    /// # Errors
    ///
    /// What the finder or the registry throws, other than
    /// `IconNotFoundException`.
    pub fn warm(
        &self,
        mut on_success: impl FnMut(&str, &Icon),
        mut on_failure: impl FnMut(&str, &Error),
    ) -> Result<(), Error> {
        for name in self.icons.icons() {
            let name = name?;
            match self.registry.get_with_refresh(&name, true) {
                Ok(icon) => on_success(&name, &icon),
                Err(e @ Error::IconNotFound(_)) => on_failure(&name, &e),
                Err(e) => return Err(e),
            }
        }

        Ok(())
    }

    /// `isOptional()`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "CacheWarmerInterface's instance method")]
    pub const fn is_optional(&self) -> bool {
        true
    }

    /// `warmUp($cacheDir, $buildDir)`: warms the icons that are not cached
    /// yet, and never fails. An icon that cannot be warmed is left to its
    /// first rendering, which reports the error. No file is preloaded.
    #[must_use]
    pub fn warm_up(&self, _cache_dir: &str, _build_dir: Option<&str>) -> Vec<String> {
        for name in self.icons.icons() {
            // catch (\Exception): a failing finder ends the loop
            let Ok(name) = name else {
                break;
            };
            // catch (\Exception): a failing icon is skipped
            let _ = self.registry.get(&name);
        }

        Vec::new()
    }
}
