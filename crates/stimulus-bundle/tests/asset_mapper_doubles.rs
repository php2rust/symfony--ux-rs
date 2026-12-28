//! Test doubles for the `AssetMapper` tests: PHPUnit's mocks and stubs of
//! `AssetMapperInterface` and `ImportMapConfigReader`, answering with
//! callbacks and counting calls.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "symfony-asset-mapper takes its assets and services as Arc"
)]

use std::iter;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use symfony_asset_mapper::import_map::{
    ImportMapConfig, ImportMapEntries, ImportMapEntry, ImportMapType,
};
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, MappedAssetArgs, Result};

type Lookup = dyn Fn(&[u8]) -> Option<Arc<MappedAsset>> + Send + Sync;

/// `new MappedAsset($logicalPath, $sourcePath, content: $content)`.
pub fn mapped_asset(
    logical_path: &[u8],
    source_path: &[u8],
    content: Option<&[u8]>,
) -> Arc<MappedAsset> {
    Arc::new(MappedAsset::with(
        logical_path,
        MappedAssetArgs {
            source_path: Some(source_path.to_vec()),
            content: content.map(<[u8]>::to_vec),
            ..MappedAssetArgs::default()
        },
    ))
}

/// A mock of `AssetMapperInterface`: `getAsset()` and
/// `getAssetFromSourcePath()` answer with callbacks (null when unset).
#[derive(Default)]
pub struct AssetMapperDouble {
    get_asset: Option<Box<Lookup>>,
    get_asset_from_source_path: Option<Box<Lookup>>,
    /// The `getAsset()` calls.
    pub get_asset_calls: AtomicUsize,
    /// The `getAssetFromSourcePath()` calls.
    pub source_path_calls: AtomicUsize,
}

impl AssetMapperDouble {
    /// `->method('getAsset')->willReturnCallback($callback)`.
    #[must_use]
    pub fn on_get_asset(
        mut self,
        callback: impl Fn(&[u8]) -> Option<Arc<MappedAsset>> + Send + Sync + 'static,
    ) -> Self {
        self.get_asset = Some(Box::new(callback));
        self
    }

    /// `->method('getAssetFromSourcePath')->willReturnCallback($callback)`.
    #[must_use]
    pub fn on_source_path(
        mut self,
        callback: impl Fn(&[u8]) -> Option<Arc<MappedAsset>> + Send + Sync + 'static,
    ) -> Self {
        self.get_asset_from_source_path = Some(Box::new(callback));
        self
    }
}

impl AssetMapperInterface for AssetMapperDouble {
    fn get_asset(&self, logical_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        self.get_asset_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.get_asset.as_ref().and_then(|f| f(logical_path)))
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(iter::empty())
    }

    fn get_asset_from_source_path(&self, source_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        self.source_path_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self
            .get_asset_from_source_path
            .as_ref()
            .and_then(|f| f(source_path)))
    }

    fn get_public_path(&self, _logical_path: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

type FindEntry = dyn Fn(&[u8]) -> Option<ImportMapEntry> + Send + Sync;

/// A mock of `ImportMapConfigReader`: `findRootImportMapEntry()` answers
/// with a callback (null when unset).
#[derive(Default)]
pub struct ImportMapConfigDouble {
    find_root: Option<Box<FindEntry>>,
    /// The `findRootImportMapEntry()` calls.
    pub find_root_calls: AtomicUsize,
}

impl ImportMapConfigDouble {
    /// `->method('findRootImportMapEntry')->willReturnCallback($callback)`.
    #[must_use]
    pub fn on_find_root(
        mut self,
        callback: impl Fn(&[u8]) -> Option<ImportMapEntry> + Send + Sync + 'static,
    ) -> Self {
        self.find_root = Some(Box::new(callback));
        self
    }
}

impl ImportMapConfig for ImportMapConfigDouble {
    fn get_entries(&self) -> Result<ImportMapEntries> {
        Ok(ImportMapEntries::default())
    }

    fn write_entries(&self, _entries: ImportMapEntries) -> Result<()> {
        Ok(())
    }

    fn find_root_import_map_entry(&self, module_name: &[u8]) -> Result<Option<ImportMapEntry>> {
        self.find_root_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.find_root.as_ref().and_then(|f| f(module_name)))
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
        ImportMapEntry::create_remote(
            import_name,
            r#type,
            Vec::new(),
            version,
            package_module_specifier,
            is_entrypoint,
        )
    }

    fn convert_path_to_filesystem_path(&self, _path: &[u8]) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn convert_filesystem_path_to_path(&self, _filesystem_path: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

/// The calls a counter saw.
pub fn calls(counter: &AtomicUsize) -> usize {
    counter.load(Ordering::SeqCst)
}
