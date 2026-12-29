//! Port of `LocalStorage`: files in a directory of the host.
//!
//! Upstream: symfony/ux-upload src/Storage/LocalStorage.php

use php_value::PhpArray;
use php_value::clock::time;
use php_value::path::{basename, dirname};
use php_value::stream::{fclose, fwrite, stream_get_contents};
use symfony_filesystem::php::{file_get_contents, tempnam};
use symfony_filesystem::{Filesystem, Path};
use symfony_finder::fs::{self, file_exists, glob_dirs, is_file};
use symfony_lock::lock_factory::LockFactory;

use super::abstract_storage::{
    Assembly, CompletedPrefix, Prune, assert_session_exists, assert_upload_id, decode_metadata,
    different_content, is_expired_completed_file, lock_factory, metadata_to_prune, pending_key,
    session_to_assemble, with_prune_lock,
};
use super::{
    AssembledUpload, ChunkWriteResult, Content, PrunableStorageInterface, StorageInterface,
};
use crate::exception::{Error, Result, Throwable};
use crate::php::{fopen, get_int, hash_equals, intval, json_encode, sha256};
use crate::security::UploadContext;

const DIRECTORY_MODE: u32 = 0o777;

/// `LocalStorage`.
#[derive(Debug)]
pub struct LocalStorage {
    directory: String,
    temp_dir: String,
    filesystem: Filesystem,
    completed_prefix: CompletedPrefix,
    lock_factory: LockFactory,
}

impl LocalStorage {
    /// `new LocalStorage($directory, $tempDir, new Filesystem(),
    /// $completedPrefix, $lockFactory)`; `None` is the default of a
    /// parameter.
    ///
    /// # Errors
    ///
    /// As [`CompletedPrefix::new()`], and the lock store's error when the
    /// directory of the default store cannot be used.
    pub fn new(
        directory: impl Into<String>,
        temp_dir: impl Into<String>,
        completed_prefix: Option<&str>,
        factory: Option<LockFactory>,
    ) -> Result<Self> {
        Ok(Self {
            directory: directory.into(),
            temp_dir: temp_dir.into(),
            filesystem: Filesystem,
            completed_prefix: CompletedPrefix::new(completed_prefix)?,
            lock_factory: lock_factory(factory)?,
        })
    }

    /// `getDirectory()`.
    #[must_use]
    pub fn get_directory(&self) -> &str {
        &self.directory
    }

    /// `Path::join($this->directory, $path)`.
    fn full_path(&self, path: &str) -> Result<Vec<u8>> {
        Ok(Path::join(&[self.directory.as_bytes(), path.as_bytes()])?)
    }

    fn upload_dir(&self, upload_id: &str) -> Result<Vec<u8>> {
        let upload_id = assert_upload_id(upload_id)?;
        Ok(Path::join(&[
            self.temp_dir.as_bytes(),
            upload_id.as_bytes(),
        ])?)
    }

    /// `$this->pendingDir().'/'.$name`.
    fn pending(&self, name: &str) -> Vec<u8> {
        format!("{}/.pending/{name}", self.temp_dir).into_bytes()
    }

    fn pending_marker(&self, upload_id: &str, metadata: &PhpArray) -> Vec<u8> {
        self.pending(&format!("{}/{upload_id}", pending_key(metadata)))
    }

    fn remove_all(&self, paths: &[Vec<u8>]) -> Result<()> {
        let paths: Vec<&[u8]> = paths.iter().map(Vec::as_slice).collect();
        Ok(self.filesystem.remove(&paths)?)
    }

    fn write_chunks(
        upload_dir: &[u8],
        metadata: &PhpArray,
        assembly: &mut Assembly<'_>,
    ) -> Result<()> {
        for index in 0..get_int(metadata, "totalChunks").unwrap_or_default() {
            let path = chunk_path(upload_dir, index);
            if !file_exists(&path) {
                return Err(Error::storage(format!("Missing chunk: {index}")));
            }
            let chunk = fopen(&path, "r")
                .ok_or_else(|| Error::storage(format!("Cannot open chunk: {index}")))?;
            assembly.add(index, &chunk)?;
        }
        Ok(())
    }

    fn prune_completed_files(&self) -> Result<()> {
        let directory = self.full_path(self.completed_prefix.trimmed())?;
        if !file_exists(&directory) {
            return Ok(());
        }
        for path in glob(join(&directory, "/*")) {
            let name = String::from_utf8_lossy(basename(&path)).into_owned();
            if is_file(&path) && is_expired_completed_file(&name) {
                self.filesystem.remove(&[&path])?;
            }
        }
        Ok(())
    }

    fn prune_session(&self, upload_dir: &[u8], upload_id: &str, cutoff: i64) -> Result<()> {
        let metadata_file = join(upload_dir, "/metadata.json");
        if !file_exists(&metadata_file) {
            return self.abort(upload_id);
        }
        let json = file_get_contents(&metadata_file).unwrap_or_default();
        metadata_to_prune(&json).map_or_else(
            |_| self.abort(upload_id),
            |metadata| Prune::of(&metadata, cutoff).run(self, upload_id),
        )
    }

    /// Removes the markers of the sessions that are gone. A crash between
    /// the two writes would count in the quota of a context for ever.
    fn prune_pending_markers(&self) -> Result<()> {
        for marker in glob(self.pending("*/*")) {
            let session = [self.temp_dir.as_bytes(), b"/", basename(&marker)].concat();
            if !file_exists(&session) {
                self.filesystem.remove(&[&marker])?;
            }
        }
        Ok(())
    }
}

fn join(directory: &[u8], name: &str) -> Vec<u8> {
    [directory, name.as_bytes()].concat()
}

/// `glob($pattern)`.
fn glob(pattern: Vec<u8>) -> Vec<Vec<u8>> {
    fs::glob(&separators(pattern), false)
}

/// The separators of a `glob()` pattern. PHP's `glob()` takes `\` as a separator on Windows,
/// and the port of it as an escape on every system.
fn separators(pattern: Vec<u8>) -> Vec<u8> {
    if cfg!(windows) {
        String::from_utf8_lossy(&pattern).replace('\\', "/").into()
    } else {
        pattern
    }
}

fn chunk_path(upload_dir: &[u8], index: i64) -> Vec<u8> {
    join(upload_dir, &format!("/chunk_{index}"))
}

impl StorageInterface for LocalStorage {
    fn write(&self, path: &str, content: Content) -> Result<()> {
        let full_path = self.full_path(path)?;
        self.filesystem
            .mkdir(&dirname(&full_path), DIRECTORY_MODE)?;
        let content = match content {
            Content::Bytes(bytes) => bytes,
            Content::Stream(stream) => stream_get_contents(&stream, None, -1)?
                .unwrap_or_default()
                .as_bytes()
                .to_vec(),
        };
        Ok(self.filesystem.dump_file(&full_path, &content)?)
    }

    fn read(&self, path: &str) -> Result<Content> {
        if !self.exists(path)? {
            return Err(Error::storage(format!("File \"{path}\" not found.")));
        }
        fopen(&self.full_path(path)?, "r")
            .map(Content::Stream)
            .ok_or_else(|| Error::storage(format!("Cannot open file for reading: \"{path}\"")))
    }

    fn delete(&self, path: &str) -> Result<()> {
        Ok(self.filesystem.remove(&[&self.full_path(path)?])?)
    }

    fn exists(&self, path: &str) -> Result<bool> {
        Ok(file_exists(&self.full_path(path)?))
    }

    fn initiate(&self, upload_id: &str, metadata: &PhpArray) -> Result<()> {
        let json = json_encode(metadata)?;
        let upload_dir = self.upload_dir(upload_id)?;
        self.filesystem.mkdir(&upload_dir, DIRECTORY_MODE)?;
        self.filesystem
            .dump_file(&join(&upload_dir, "/metadata.json"), &json)?;
        Ok(self
            .filesystem
            .dump_file(&self.pending_marker(upload_id, metadata), b"")?)
    }

    fn store_chunk(
        &self,
        upload_id: &str,
        index: i64,
        data: &[u8],
        digest: &str,
    ) -> Result<ChunkWriteResult> {
        assert_session_exists(self, upload_id)?;
        let path = chunk_path(&self.upload_dir(upload_id)?, index);
        let Some(handle) = fopen(&path, "x") else {
            return match file_get_contents(&path) {
                Ok(existing) if hash_equals(digest.as_bytes(), sha256(&existing).as_bytes()) => {
                    Ok(ChunkWriteResult::AlreadyPresent)
                }
                _ => Err(different_content(index)),
            };
        };
        let written = fwrite(&handle, data);
        fclose(&handle)?;
        if written?.and_then(|length| usize::try_from(length).ok()) != Some(data.len()) {
            return Err(Error::storage(format!("Unable to write chunk {index}.")));
        }
        Ok(ChunkWriteResult::Stored)
    }

    fn list_chunks(&self, upload_id: &str) -> Result<Vec<i64>> {
        let upload_dir = self.upload_dir(upload_id)?;
        if !file_exists(&upload_dir) {
            return Ok(Vec::new());
        }
        let mut indices: Vec<i64> = glob(join(&upload_dir, "/chunk_*"))
            .iter()
            .map(|path| intval(&basename(path)[b"chunk_".len()..]))
            .collect();
        indices.sort_unstable();
        Ok(indices)
    }

    fn get_metadata(&self, upload_id: &str) -> Result<Option<PhpArray>> {
        let metadata_file = join(&self.upload_dir(upload_id)?, "/metadata.json");
        if !file_exists(&metadata_file) {
            return Ok(None);
        }
        let json = file_get_contents(&metadata_file).unwrap_or_default();
        decode_metadata(upload_id, &json).map(Some)
    }

    fn assemble(
        &self,
        upload_id: &str,
        hash_algorithm: Option<&str>,
        expires_at: Option<i64>,
    ) -> Result<AssembledUpload> {
        let (metadata, expires_at) = session_to_assemble(self, upload_id, expires_at)?;
        let upload_dir = self.upload_dir(upload_id)?;
        let final_path = self
            .completed_prefix
            .generate_path(upload_id, &metadata, expires_at);
        let full_final_path = self.full_path(&final_path)?;
        let directory = dirname(&full_final_path);
        let shown = String::from_utf8_lossy(&full_final_path);
        self.filesystem.mkdir(&directory, DIRECTORY_MODE)?;
        if file_exists(&full_final_path) {
            // A completed session returns before the assembly. A file here is
            // what an interrupted attempt left.
            self.filesystem.remove(&[&full_final_path])?;
        }
        let prefix = format!(".ux-upload-{upload_id}-");
        let Some(partial_path) = tempnam(&directory, prefix.as_bytes()).value else {
            return Err(Error::storage(format!(
                "Cannot create temporary assembly file beside: \"{shown}\""
            )));
        };
        let Some(final_file) = fopen(&partial_path, "w") else {
            self.filesystem.remove(&[&partial_path])?;
            return Err(Error::storage(format!(
                "Cannot open file for writing: \"{shown}\""
            )));
        };
        let assembled = Assembly::new(
            &final_file,
            "Cannot write assembled upload.",
            hash_algorithm,
        )
        .and_then(|mut assembly| {
            Self::write_chunks(&upload_dir, &metadata, &mut assembly)?;
            Ok(assembly.finish(final_path.clone()))
        });
        fclose(&final_file)?;
        let assembled = match assembled {
            Ok(assembled) => assembled,
            Err(error) => {
                self.filesystem.remove(&[&partial_path])?;
                return Err(error);
            }
        };
        if let Err(error) = self
            .filesystem
            .rename(&partial_path, &full_final_path, true)
        {
            self.filesystem.remove(&[&partial_path])?;
            return Err(Error::storage_with(
                format!("Cannot publish assembled upload: \"{final_path}\""),
                Throwable::from(Box::new(error) as Box<_>),
            ));
        }
        Ok(assembled)
    }

    fn complete_session(&self, upload_id: &str, metadata: &PhpArray) -> Result<()> {
        let upload_dir = self.upload_dir(upload_id)?;
        self.filesystem.mkdir(&upload_dir, DIRECTORY_MODE)?;
        self.remove_all(&glob(join(&upload_dir, "/chunk_*")))?;
        self.filesystem.dump_file(
            &join(&upload_dir, "/metadata.json"),
            &json_encode(metadata)?,
        )?;
        Ok(self
            .filesystem
            .remove(&[&self.pending_marker(upload_id, metadata)])?)
    }

    fn abort(&self, upload_id: &str) -> Result<()> {
        self.filesystem.remove(&[&self.upload_dir(upload_id)?])?;
        // The context is not known here, so the marker must be found.
        self.remove_all(&glob(self.pending(&format!("*/{upload_id}"))))
    }

    fn count_pending_by_context(&self, context: &UploadContext) -> Result<i64> {
        let markers = glob(self.pending(&format!("{}/*", context.fingerprint())));
        Ok(i64::try_from(markers.len()).unwrap_or(i64::MAX))
    }
}

impl PrunableStorageInterface for LocalStorage {
    fn prune(&self, max_age: i64) -> Result<()> {
        self.prune_completed_files()?;
        if !file_exists(self.temp_dir.as_bytes()) {
            return Ok(());
        }
        let cutoff = time() - max_age;
        // glob() and Path::join() can give other separators, so all paths
        // are canonical before the comparison.
        let kept = [
            Path::canonicalize(&self.full_path(self.completed_prefix.trimmed())?)?,
            Path::canonicalize(format!("{}/.pending", self.temp_dir).as_bytes())?,
        ];
        for upload_dir in glob_dirs(&separators(format!("{}/*", self.temp_dir).into_bytes())) {
            if kept.contains(&Path::canonicalize(&upload_dir)?) {
                continue;
            }
            let upload_id = String::from_utf8_lossy(basename(&upload_dir)).into_owned();
            with_prune_lock(&self.lock_factory, &upload_id, || {
                self.prune_session(&upload_dir, &upload_id, cutoff)
            })?;
        }
        self.prune_pending_markers()
    }
}
