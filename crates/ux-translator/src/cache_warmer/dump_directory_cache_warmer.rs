//! Port of `Symfony\UX\Translator\CacheWarmer\DumpDirectoryCacheWarmer`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/CacheWarmer/DumpDirectoryCacheWarmer.php

use symfony_filesystem::Filesystem;

use crate::error::Error;

/// `DumpDirectoryCacheWarmer::class`.
pub const CLASS: &str = "Symfony\\UX\\Translator\\CacheWarmer\\DumpDirectoryCacheWarmer";

/// `final class DumpDirectoryCacheWarmer implements CacheWarmerInterface`:
/// makes the dump directory when the container is built.
///
/// The dump directory is an `AssetMapper` path, which must exist as soon as
/// the container is built. It stays empty until `cache:warmup` or
/// `ux:translator:warm-cache` dumps the translations.
#[derive(Debug, Clone)]
pub struct DumpDirectoryCacheWarmer {
    filesystem: Filesystem,
    dump_dir: String,
}

impl DumpDirectoryCacheWarmer {
    /// `isOptional()`.
    pub const IS_OPTIONAL: bool = false;

    /// `new DumpDirectoryCacheWarmer($filesystem, $dumpDir)`.
    #[must_use]
    pub const fn new(filesystem: Filesystem, dump_dir: String) -> Self {
        Self {
            filesystem,
            dump_dir,
        }
    }

    /// `warmUp($cacheDir, $buildDir)`, which uses neither directory and
    /// has no file to preload.
    ///
    /// # Errors
    ///
    /// What `Filesystem::mkdir()` throws.
    pub fn warm_up(&self) -> Result<(), Error> {
        self.filesystem
            .mkdir(self.dump_dir.as_bytes(), 0o777)
            .map_err(|error| Error::from(&error))
    }
}
