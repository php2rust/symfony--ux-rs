//! `PreviewImportMapConfigReader`: adds one entrypoint per previewed kit
//! to the importmap, without ever writing them to importmap.php.
//!
//! Upstream extends `ImportMapConfigReader` and passes the parent its
//! config path and package storage, which it never uses: here it is a
//! decorator over the [`ImportMapConfig`] trait.
//!
//! Upstream: symfony/ux-toolkit src/Preview/PreviewImportMapConfigReader.php

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use symfony_asset_mapper::Result;
use symfony_asset_mapper::import_map::{
    ImportMapConfig, ImportMapEntries, ImportMapEntry, ImportMapType,
};

/// `final class PreviewImportMapConfigReader extends ImportMapConfigReader`.
pub struct PreviewImportMapConfigReader {
    inner: Box<dyn ImportMapConfig>,
    /// Import name => absolute path of the generated JavaScript file.
    entrypoints: Vec<(Vec<u8>, Vec<u8>)>,
    entries: Mutex<Option<ImportMapEntries>>,
}

impl fmt::Debug for PreviewImportMapConfigReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreviewImportMapConfigReader")
            .field("entrypoints", &self.entrypoints)
            .finish_non_exhaustive()
    }
}

impl PreviewImportMapConfigReader {
    /// `new PreviewImportMapConfigReader($inner, $entrypoints, ...)`:
    /// `entrypoints` maps an import name to the absolute path of the
    /// generated JavaScript file.
    pub fn new(inner: Box<dyn ImportMapConfig>, entrypoints: Vec<(Vec<u8>, Vec<u8>)>) -> Self {
        Self {
            inner,
            entrypoints,
            entries: Mutex::new(None),
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the cache holds entries replaced whole, so a poisoned lock holds a whole value"
    )]
    fn cache(&self) -> MutexGuard<'_, Option<ImportMapEntries>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn entrypoint(&self, import_name: &[u8]) -> Option<&[u8]> {
        self.entrypoints
            .iter()
            .find(|(name, _)| name == import_name)
            .map(|(_, path)| path.as_slice())
    }
}

impl ImportMapConfig for PreviewImportMapConfigReader {
    fn get_entries(&self) -> Result<ImportMapEntries> {
        let cached = self.cache().clone();
        if let Some(entries) = cached {
            return Ok(entries);
        }

        let mut entries = ImportMapEntries::new(self.inner.get_entries()?.iter().cloned());
        for (import_name, path) in &self.entrypoints {
            if !entries.has(import_name) {
                entries.add(ImportMapEntry::create_local(
                    import_name.clone(),
                    ImportMapType::Js,
                    path.clone(),
                    true,
                ));
            }
        }

        *self.cache() = Some(entries.clone());
        Ok(entries)
    }

    fn write_entries(&self, entries: ImportMapEntries) -> Result<()> {
        let mut host_entries = ImportMapEntries::default();
        for entry in entries.iter() {
            if self.entrypoint(&entry.import_name) != Some(entry.path.as_slice()) {
                host_entries.add(entry.clone());
            }
        }

        *self.cache() = None;
        self.inner.write_entries(host_entries)
    }

    fn create_remote_entry(
        &self,
        import_name: &[u8],
        r#type: ImportMapType,
        version: &[u8],
        package_module_specifier: &[u8],
        is_entrypoint: bool,
        _use_esm: bool,
    ) -> ImportMapEntry {
        self.inner.create_remote_entry(
            import_name,
            r#type,
            version,
            package_module_specifier,
            is_entrypoint,
            // upstream does not pass `$useEsm` on: its default
            true,
        )
    }

    fn convert_path_to_filesystem_path(&self, path: &[u8]) -> Result<Vec<u8>> {
        self.inner.convert_path_to_filesystem_path(path)
    }

    fn convert_filesystem_path_to_path(&self, filesystem_path: &[u8]) -> Option<Vec<u8>> {
        self.inner.convert_filesystem_path_to_path(filesystem_path)
    }
}
