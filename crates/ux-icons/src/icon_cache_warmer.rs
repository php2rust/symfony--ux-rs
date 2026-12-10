//! Port of `Symfony\UX\Icons\IconCacheWarmer` (internal): fetches the
//! icons an application uses into the cache.
//!
//! symfony/http-kernel's `CacheWarmerInterface` is not ported in
//! symfony-rs yet, so its two methods are inherent methods here.
//!
//! Upstream: symfony/ux-icons src/IconCacheWarmer.php

use std::borrow::Borrow;
use std::marker::PhantomData;

use symfony_cache_contracts::CacheInterface;

use crate::exception::Error;
use crate::icon::Icon;
use crate::icon_finder_interface::IconFinderInterface;
use crate::icon_registry_interface::IconRegistryInterface;
use crate::registry::cache_icon_registry::CacheIconRegistry;

/// `IconCacheWarmer`. The registry `P` is a `CacheIconRegistry<R, C>`,
/// owned or shared (a container's service).
pub struct IconCacheWarmer<R, C, F, P = CacheIconRegistry<R, C>> {
    registry: P,
    icons: F,
    cache_icon_registry: PhantomData<fn() -> (R, C)>,
}

impl<R, C, F, P> IconCacheWarmer<R, C, F, P>
where
    R: IconRegistryInterface,
    C: CacheInterface,
    F: IconFinderInterface,
    P: Borrow<CacheIconRegistry<R, C>>,
{
    /// `new IconCacheWarmer($registry, $icons)`.
    pub const fn new(registry: P, icons: F) -> Self {
        Self {
            registry,
            icons,
            cache_icon_registry: PhantomData,
        }
    }

    /// The registry.
    pub fn registry(&self) -> &CacheIconRegistry<R, C> {
        self.registry.borrow()
    }

    /// The finder.
    pub const fn icons(&self) -> &F {
        &self.icons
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
            match self.registry().get_with_refresh(&name, true) {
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
            let _ = self.registry().get(&name);
        }

        Vec::new()
    }
}

/// `IconCacheWarmer::warm()`, for a command that takes any warmer (one it
/// owns, or a container's service).
pub trait WarmIcons: Send + Sync {
    /// `warm($onSuccess, $onFailure)`.
    ///
    /// # Errors
    ///
    /// What the finder or the registry throws, other than
    /// `IconNotFoundException`.
    fn warm(
        &self,
        on_success: &mut dyn FnMut(&str, &Icon),
        on_failure: &mut dyn FnMut(&str, &Error),
    ) -> Result<(), Error>;
}

impl<R, C, F, P> WarmIcons for IconCacheWarmer<R, C, F, P>
where
    R: IconRegistryInterface,
    C: CacheInterface,
    F: IconFinderInterface,
    P: Borrow<CacheIconRegistry<R, C>> + Send + Sync,
{
    fn warm(
        &self,
        on_success: &mut dyn FnMut(&str, &Icon),
        on_failure: &mut dyn FnMut(&str, &Error),
    ) -> Result<(), Error> {
        Self::warm(self, on_success, on_failure)
    }
}
