//! Port of `Symfony\UX\Router\EventListener\RefreshRoutesListener`
//! (internal): re-dumps the routes in debug mode when they changed since
//! the last dump.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router src/EventListener/RefreshRoutesListener.php

#![expect(
    clippy::disallowed_types,
    reason = "the router, the dumper and the cache factory are services the listener shares (Arc), as PHP shares objects"
)]

use std::path::Path;
use std::sync::Arc;
use std::{fmt, fs};

use php_value::serialize::serialize;
use php_value::{PhpArray, Value};
use symfony_config::config_cache::ConfigCacheInterface;
use symfony_config::resource::xxh128;
use symfony_config::{ConfigCacheFactoryInterface, Error as ConfigError};

use crate::cache_warmer::routes_cache_warmer::{DumpOptions, DumpRoutes, RouteCollectionSource};
use crate::error::Error;

/// `RefreshRoutesListener::class`.
pub const CLASS: &str = "Symfony\\UX\\Router\\EventListener\\RefreshRoutesListener";

/// The config cache factory the listener is given.
pub type SharedConfigCacheFactory = Arc<dyn ConfigCacheFactoryInterface + Send + Sync>;

/// `final class RefreshRoutesListener`.
pub struct RefreshRoutesListener {
    router: Arc<dyn RouteCollectionSource>,
    routes_dumper: Arc<dyn DumpRoutes>,
    config_cache_factory: SharedConfigCacheFactory,
    options: DumpOptions,
    cache_path: String,
}

impl fmt::Debug for RefreshRoutesListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RefreshRoutesListener")
            .field("options", &self.options)
            .field("cache_path", &self.cache_path)
            .finish_non_exhaustive()
    }
}

/// A config error as the package's error.
fn config_error(error: &ConfigError) -> Error {
    Error::new(
        error.class().name(),
        String::from_utf8_lossy(error.get_message()).into_owned(),
    )
}

impl RefreshRoutesListener {
    /// `new RefreshRoutesListener($router, $routesDumper,
    /// $configCacheFactory, $cacheDir, $dumpDir, $dumpTypeScript,
    /// $routesPatterns, $defaultLocale)`: `$dumpDir` and the last three
    /// arguments are `options`.
    #[must_use]
    pub fn new(
        router: Arc<dyn RouteCollectionSource>,
        routes_dumper: Arc<dyn DumpRoutes>,
        config_cache_factory: SharedConfigCacheFactory,
        cache_dir: &str,
        options: DumpOptions,
    ) -> Self {
        let key = Value::Array(PhpArray::list([
            Value::from(options.dump_dir.as_str()),
            Value::Bool(options.dump_type_script),
            Value::Array(PhpArray::list(
                options
                    .routes_patterns
                    .iter()
                    .map(|pattern| Value::from(pattern.as_str())),
            )),
            Value::from(options.default_locale.as_str()),
        ]));
        let hash = xxh128(serialize(&key).as_bytes());
        let cache_path = format!(
            "{cache_dir}/ux_router/routes.{}",
            String::from_utf8_lossy(&hash)
        );
        Self {
            router,
            routes_dumper,
            config_cache_factory,
            options,
            cache_path,
        }
    }

    /// `__invoke($event)`: `is_main_request` is `$event->isMainRequest()`.
    ///
    /// # Errors
    ///
    /// What the router, the dumper and the config cache throw.
    pub fn invoke(&self, is_main_request: bool) -> Result<(), Error> {
        if !is_main_request {
            return Ok(());
        }

        let mut dumped = false;
        let mut failure: Option<Error> = None;

        let mut cache = self
            .config_cache_factory
            .cache(self.cache_path.as_bytes(), &mut |cache| {
                match self.dump(cache) {
                    Ok(()) => dumped = true,
                    Err(error) => failure = Some(error),
                }
                Ok(())
            })
            .map_err(|e| config_error(&e))?;
        if let Some(error) = failure {
            return Err(error);
        }

        // The dumped files can also be rewritten by another configuration, the cache warmer or by hand
        if !dumped {
            let path = String::from_utf8_lossy(cache.get_path()).into_owned();
            // file_get_contents() of a missing file gives false
            let content = fs::read(&path).ok();
            if content.as_deref() != Some(self.hash_dumped_files().as_slice()) {
                self.dump(cache.as_mut())?;
            }
        }

        Ok(())
    }

    fn dump(&self, cache: &mut dyn ConfigCacheInterface) -> Result<(), Error> {
        let routes = self.router.route_collection()?;
        self.routes_dumper.dump(&routes, &self.options)?;

        cache
            .write(&self.hash_dumped_files(), Some(&routes.resources()))
            .map_err(|e| config_error(&e))
    }

    fn hash_dumped_files(&self) -> Vec<u8> {
        let files: &[&str] = if self.options.dump_type_script {
            &["index.js", "index.d.ts"]
        } else {
            &["index.js"]
        };
        let mut content = Vec::new();

        for file in files {
            let path = format!("{}/{file}", self.options.dump_dir);
            if !Path::new(&path).is_file() {
                return Vec::new();
            }

            // hash_update_file() of a file that cannot be read gives false
            if let Ok(bytes) = fs::read(&path) {
                content.extend_from_slice(&bytes);
            }
        }

        xxh128(&content)
    }
}
