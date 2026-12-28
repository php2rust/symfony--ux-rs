//! Port of `Symfony\UX\Router\CacheWarmer\DumpDirectoryCacheWarmer`
//! (internal).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router src/CacheWarmer/DumpDirectoryCacheWarmer.php

use symfony_filesystem::Filesystem;

use crate::cache_warmer::routes_cache_warmer::WarmUp;
use crate::error::Error;

/// `DumpDirectoryCacheWarmer::class`.
pub const CLASS: &str = "Symfony\\UX\\Router\\CacheWarmer\\DumpDirectoryCacheWarmer";

/// `final class DumpDirectoryCacheWarmer implements CacheWarmerInterface`:
/// creates the dump directory when the container is built.
///
/// The dump directory is an `AssetMapper` path, which must exist as soon as
/// the container is built. It stays empty until `cache:warmup`,
/// `ux:router:warm-cache` or, in debug mode, the next request dumps the
/// routes.
#[derive(Debug)]
pub struct DumpDirectoryCacheWarmer {
    filesystem: Filesystem,
    dump_dir: String,
}

impl DumpDirectoryCacheWarmer {
    /// `new DumpDirectoryCacheWarmer($filesystem, $dumpDir)`.
    #[must_use]
    pub const fn new(filesystem: Filesystem, dump_dir: String) -> Self {
        Self {
            filesystem,
            dump_dir,
        }
    }

    /// `isOptional()`.
    #[must_use]
    #[expect(
        clippy::unused_self,
        reason = "the method of a PHP object, called on it"
    )]
    pub const fn is_optional(&self) -> bool {
        false
    }
}

impl WarmUp for DumpDirectoryCacheWarmer {
    fn warm_up(&self, _cache_dir: &str, _build_dir: Option<&str>) -> Result<Vec<String>, Error> {
        self.filesystem.mkdir(self.dump_dir.as_bytes(), 0o777)?;

        Ok(Vec::new())
    }
}
