//! Port of `Symfony\UX\Router\CacheWarmer\RoutesCacheWarmer` (internal).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router src/CacheWarmer/RoutesCacheWarmer.php

#![expect(
    clippy::disallowed_types,
    reason = "the router and the dumper are services the warmer shares (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use symfony_routing::route_collection::RouteCollection;

use crate::error::Error;
use crate::routes_dumper::RoutesDumper;

/// `RoutesCacheWarmer::class`.
pub const CLASS: &str = "Symfony\\UX\\Router\\CacheWarmer\\RoutesCacheWarmer";

/// What the warmer calls on its `RouterInterface`: `getRouteCollection()`.
pub trait RouteCollectionSource: Send + Sync {
    /// `getRouteCollection()`.
    ///
    /// # Errors
    ///
    /// What the router throws.
    fn route_collection(&self) -> Result<RouteCollection, Error>;
}

/// What `WarmCacheCommand` calls on its warmer: `warmUp()`.
pub trait WarmUp: Send + Sync {
    /// `warmUp($cacheDir, $buildDir)`: the files to preload.
    ///
    /// # Errors
    ///
    /// What the warm-up throws.
    fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Vec<String>, Error>;
}

/// The dump arguments the warmer and the listener share:
/// `$dumpDir, $dumpTypeScript, $routesPatterns, $defaultLocale`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DumpOptions {
    /// `$dumpDir`.
    pub dump_dir: String,
    /// `$dumpTypeScript`.
    pub dump_type_script: bool,
    /// `$routesPatterns`.
    pub routes_patterns: Vec<String>,
    /// `$defaultLocale`.
    pub default_locale: String,
}

/// What the warmer and the listener call on their `RoutesDumper`:
/// `dump()`.
pub trait DumpRoutes: Send + Sync {
    /// `dump($routes, $dumpDir, $dumpTypeScript, $routesPatterns,
    /// $defaultLocale)`, the last four arguments `options`.
    ///
    /// # Errors
    ///
    /// What the dumper throws.
    fn dump(&self, routes: &RouteCollection, options: &DumpOptions) -> Result<(), Error>;
}

impl DumpRoutes for RoutesDumper {
    fn dump(&self, routes: &RouteCollection, options: &DumpOptions) -> Result<(), Error> {
        Self::dump(
            self,
            routes,
            &options.dump_dir,
            options.dump_type_script,
            &options.routes_patterns,
            &options.default_locale,
        )
    }
}

/// `class RoutesCacheWarmer implements CacheWarmerInterface`: dumps the
/// router's routes.
pub struct RoutesCacheWarmer {
    router: Arc<dyn RouteCollectionSource>,
    routes_dumper: Arc<dyn DumpRoutes>,
    options: DumpOptions,
}

impl fmt::Debug for RoutesCacheWarmer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RoutesCacheWarmer")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl RoutesCacheWarmer {
    /// `new RoutesCacheWarmer($router, $routesDumper, $dumpDir,
    /// $dumpTypeScript, $routesPatterns, $defaultLocale)`: the last four
    /// arguments are `options`.
    #[must_use]
    pub fn new(
        router: Arc<dyn RouteCollectionSource>,
        routes_dumper: Arc<dyn DumpRoutes>,
        options: DumpOptions,
    ) -> Self {
        Self {
            router,
            routes_dumper,
            options,
        }
    }

    /// `isOptional()`: loading the routes can need services that are not
    /// ready when the container is built, such as a database.
    #[must_use]
    #[expect(
        clippy::unused_self,
        reason = "the method of a PHP object, called on it"
    )]
    pub const fn is_optional(&self) -> bool {
        true
    }
}

impl WarmUp for RoutesCacheWarmer {
    fn warm_up(&self, _cache_dir: &str, _build_dir: Option<&str>) -> Result<Vec<String>, Error> {
        let routes = self.router.route_collection()?;
        self.routes_dumper.dump(&routes, &self.options)?;

        Ok(Vec::new())
    }
}
