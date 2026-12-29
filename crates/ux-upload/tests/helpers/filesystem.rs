//! `FilesystemOperator`s: Flysystem on a real local adapter, and a stub.
//!
//! Upstream: none

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use php_value::stream::{Resource, stream_get_contents, temp_stream};
use symfony_ux_upload::storage::flysystem::{
    FilesystemError, FilesystemOperator, FilesystemResult, StorageAttributes,
};

/// `new Filesystem(new LocalFilesystemAdapter($root))`, as far as the tests
/// need it.
pub struct LocalFilesystem(pub PathBuf);

impl LocalFilesystem {
    fn list(&self, location: &str, deep: bool, found: &mut Vec<StorageAttributes>) {
        let Ok(entries) = fs::read_dir(self.0.join(location)) else {
            return;
        };
        for entry in entries.map(Result::unwrap) {
            let path = format!("{location}/{}", entry.file_name().to_str().unwrap());
            if entry.file_type().unwrap().is_dir() {
                found.push(StorageAttributes::Directory(path.clone()));
                if deep {
                    self.list(&path, deep, found);
                }
            } else {
                found.push(StorageAttributes::File(path));
            }
        }
    }
}

impl FilesystemOperator for LocalFilesystem {
    fn file_exists(&self, location: &str) -> FilesystemResult<bool> {
        Ok(self.0.join(location).is_file())
    }

    fn directory_exists(&self, location: &str) -> FilesystemResult<bool> {
        Ok(self.0.join(location).is_dir())
    }

    fn read(&self, location: &str) -> FilesystemResult<Vec<u8>> {
        fs::read(self.0.join(location)).map_err(|error| {
            let message = format!("Unable to read file from location: {location}. {error}");
            FilesystemError::new("UnableToReadFile", message)
        })
    }

    fn read_stream(&self, location: &str) -> FilesystemResult<Resource> {
        self.read(location).map(|contents| temp_stream(&contents))
    }

    fn write(&self, location: &str, contents: &[u8]) -> FilesystemResult<()> {
        let path = self.0.join(location);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
        Ok(())
    }

    fn write_stream(&self, location: &str, contents: &Resource) -> FilesystemResult<()> {
        let contents = stream_get_contents(contents, None, -1).unwrap().unwrap();
        self.write(location, contents.as_bytes())
    }

    fn delete(&self, location: &str) -> FilesystemResult<()> {
        drop(fs::remove_file(self.0.join(location)));
        Ok(())
    }

    fn delete_directory(&self, location: &str) -> FilesystemResult<()> {
        drop(fs::remove_dir_all(self.0.join(location)));
        Ok(())
    }

    fn list_contents(
        &self,
        location: &str,
        deep: bool,
    ) -> FilesystemResult<Vec<StorageAttributes>> {
        let mut found = Vec::new();
        self.list(location, deep, &mut found);
        Ok(found)
    }
}

/// What a method of a [`StubFilesystem`] returns.
pub type Returned<R> = Option<FilesystemResult<R>>;

/// `createStub(FilesystemOperator::class)` and
/// `createMock(FilesystemOperator::class)`.
#[derive(Default)]
pub struct StubFilesystem {
    /// `method('fileExists')->willReturnMap(…)`; another path throws
    /// `UnableToCheckFileExistence`.
    pub files: HashMap<&'static str, bool>,
    /// `method('read')`.
    pub read: Returned<Vec<u8>>,
    /// `method('readStream')`: the contents of the stream.
    pub read_stream: Returned<&'static str>,
    /// `method('write')`.
    pub write: Returned<()>,
    /// `method('writeStream')`.
    pub write_stream: Returned<()>,
    /// `method('delete')`.
    pub delete: Returned<()>,
    /// The directory of `directoryExists()` and the entries of
    /// `listContents()`.
    pub directory: Option<(&'static str, Vec<StorageAttributes>)>,
    pub log: Mutex<Vec<String>>,
}

impl StubFilesystem {
    /// The calls that change the filesystem, as `method(location)`.
    pub fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    fn call<R: Clone + Default>(
        &self,
        method: &str,
        location: &str,
        returned: Option<&FilesystemResult<R>>,
    ) -> FilesystemResult<R> {
        let call = format!("{method}({location})");
        self.log.lock().unwrap().push(call);
        returned.cloned().unwrap_or_else(|| Ok(R::default()))
    }
}

impl FilesystemOperator for StubFilesystem {
    fn file_exists(&self, location: &str) -> FilesystemResult<bool> {
        self.files.get(location).copied().ok_or_else(|| {
            let message = format!("Unable to check existence for: {location}");
            FilesystemError::new("UnableToCheckFileExistence", message)
        })
    }

    fn directory_exists(&self, location: &str) -> FilesystemResult<bool> {
        let directory = self.directory.as_ref();
        Ok(directory.is_some_and(|(directory, _)| *directory == location))
    }

    fn read(&self, _location: &str) -> FilesystemResult<Vec<u8>> {
        self.read.clone().unwrap_or_else(|| Ok(Vec::new()))
    }

    fn read_stream(&self, _location: &str) -> FilesystemResult<Resource> {
        let contents = self.read_stream.clone();
        let contents = contents.expect("readStream() is not configured")?;
        Ok(temp_stream(contents.as_bytes()))
    }

    fn write(&self, location: &str, contents: &[u8]) -> FilesystemResult<()> {
        let contents = String::from_utf8_lossy(contents);
        self.call(
            "write",
            &format!("{location}, {contents}"),
            self.write.as_ref(),
        )
    }

    fn write_stream(&self, location: &str, _contents: &Resource) -> FilesystemResult<()> {
        self.call("writeStream", location, self.write_stream.as_ref())
    }

    fn delete(&self, location: &str) -> FilesystemResult<()> {
        self.call("delete", location, self.delete.as_ref())
    }

    fn delete_directory(&self, location: &str) -> FilesystemResult<()> {
        self.call("deleteDirectory", location, None)
    }

    fn list_contents(
        &self,
        _location: &str,
        _deep: bool,
    ) -> FilesystemResult<Vec<StorageAttributes>> {
        let directory = self.directory.as_ref();
        Ok(directory.map_or_else(Vec::new, |(_, entries)| entries.clone()))
    }
}
