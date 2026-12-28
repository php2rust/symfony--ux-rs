//! The `AssetMapper` services the preview's services take: the remote
//! package storage and the importmap config reader, as PHP objects that
//! hold the Rust values.
//!
//! symfony-rs builds no run-time `AssetMapper` services yet: the
//! application (here, the preview test kernel) makes these objects for
//! `asset_mapper.importmap.remote_package_storage` and
//! `asset_mapper.importmap.config_reader`, and the preview's
//! constructors read them back.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::value::new_object;
use php_value::{PhpArray, PhpObject, Value};
use symfony_asset_mapper::Result;
use symfony_asset_mapper::import_map::{
    ImportMapConfig, ImportMapEntries, ImportMapEntry, ImportMapType, RemotePackageStore,
};

/// `Symfony\Component\AssetMapper\ImportMap\RemotePackageStorage`.
pub const REMOTE_PACKAGE_STORAGE: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\RemotePackageStorage";

/// `Symfony\Component\AssetMapper\ImportMap\ImportMapConfigReader`.
pub const IMPORT_MAP_CONFIG_READER: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapConfigReader";

/// A shared remote package storage, itself a storage.
#[derive(Clone)]
pub struct SharedRemotePackageStore(pub Arc<dyn RemotePackageStore>);

impl fmt::Debug for SharedRemotePackageStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SharedRemotePackageStore")
            .field(&String::from_utf8_lossy(&self.0.get_storage_dir()))
            .finish()
    }
}

impl RemotePackageStore for SharedRemotePackageStore {
    fn get_storage_dir(&self) -> Vec<u8> {
        self.0.get_storage_dir()
    }

    fn is_downloaded(&self, entry: &ImportMapEntry) -> Result<bool> {
        self.0.is_downloaded(entry)
    }

    fn is_extra_file_downloaded(
        &self,
        entry: &ImportMapEntry,
        extra_filename: &[u8],
    ) -> Result<bool> {
        self.0.is_extra_file_downloaded(entry, extra_filename)
    }

    fn save(&self, entry: &ImportMapEntry, contents: &[u8]) -> Result<()> {
        self.0.save(entry, contents)
    }

    fn save_extra_file(
        &self,
        entry: &ImportMapEntry,
        extra_filename: &[u8],
        contents: &[u8],
    ) -> Result<()> {
        self.0.save_extra_file(entry, extra_filename, contents)
    }

    fn get_download_path(
        &self,
        package_module_specifier: &[u8],
        import_map_type: ImportMapType,
    ) -> Vec<u8> {
        self.0
            .get_download_path(package_module_specifier, import_map_type)
    }
}

/// A shared importmap config reader, itself a reader.
#[derive(Clone)]
pub struct SharedImportMapConfig(pub Arc<dyn ImportMapConfig>);

impl fmt::Debug for SharedImportMapConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SharedImportMapConfig")
            .finish_non_exhaustive()
    }
}

impl ImportMapConfig for SharedImportMapConfig {
    fn get_entries(&self) -> Result<ImportMapEntries> {
        self.0.get_entries()
    }

    fn write_entries(&self, entries: ImportMapEntries) -> Result<()> {
        self.0.write_entries(entries)
    }

    fn find_root_import_map_entry(&self, module_name: &[u8]) -> Result<Option<ImportMapEntry>> {
        self.0.find_root_import_map_entry(module_name)
    }

    fn create_remote_entry(
        &self,
        import_name: &[u8],
        r#type: ImportMapType,
        version: &[u8],
        package_module_specifier: &[u8],
        is_entrypoint: bool,
        use_esm: bool,
    ) -> ImportMapEntry {
        self.0.create_remote_entry(
            import_name,
            r#type,
            version,
            package_module_specifier,
            is_entrypoint,
            use_esm,
        )
    }

    fn convert_path_to_filesystem_path(&self, path: &[u8]) -> Result<Vec<u8>> {
        self.0.convert_path_to_filesystem_path(path)
    }

    fn convert_filesystem_path_to_path(&self, filesystem_path: &[u8]) -> Option<Vec<u8>> {
        self.0.convert_filesystem_path_to_path(filesystem_path)
    }
}

/// A PHP object of the class `class` that holds a shared Rust value.
#[derive(Debug, Clone)]
pub struct SharedObject<T> {
    class: &'static str,
    /// The Rust value.
    pub inner: T,
}

impl<T: fmt::Debug + Clone + Send + Sync + 'static> SharedObject<T> {
    /// `inner` as a PHP object of the class `class`.
    #[must_use]
    pub fn value(class: &'static str, inner: T) -> Value {
        Value::Object(new_object(Self { class, inner }))
    }

    /// The Rust value of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<T> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| object.inner.clone())
    }
}

impl<T: fmt::Debug + Send + Sync + 'static> PhpObject for SharedObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The `asset_mapper.importmap.remote_package_storage` service.
pub type RemotePackageStoreObject = SharedObject<SharedRemotePackageStore>;

/// The `asset_mapper.importmap.config_reader` service (or a decorator).
pub type ImportMapConfigObject = SharedObject<SharedImportMapConfig>;
