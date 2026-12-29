//! Port of `InMemoryStorage`: files in memory, for tests.
//!
//! Upstream: symfony/ux-upload src/Storage/InMemoryStorage.php

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard};

use indexmap::IndexMap;
use php_value::PhpArray;
use php_value::clock::time;
use php_value::stream::{rewind, stream_get_contents};

use super::abstract_storage::{
    CompletedPrefix, Prune, assert_session_exists, different_content, is_expired_completed_file,
    pending_key, session_to_assemble,
};
use super::{
    AssembledUpload, ChunkWriteResult, Content, PrunableStorageInterface, StorageInterface,
};
use crate::exception::{Error, Result};
use crate::php::{get, get_int, hash, hash_equals, sha256};
use crate::security::UploadContext;

#[derive(Debug, Default)]
struct State {
    files: HashMap<String, Vec<u8>>,
    chunks: HashMap<String, BTreeMap<i64, Vec<u8>>>,
    metadata: IndexMap<String, PhpArray>,
}

/// `InMemoryStorage`.
#[derive(Debug)]
pub struct InMemoryStorage {
    completed_prefix: CompletedPrefix,
    state: Mutex<State>,
}

impl InMemoryStorage {
    /// `new InMemoryStorage($completedPrefix)`.
    ///
    /// # Errors
    ///
    /// As [`CompletedPrefix::new()`].
    pub fn new(completed_prefix: Option<&str>) -> Result<Self> {
        Ok(Self {
            completed_prefix: CompletedPrefix::new(completed_prefix)?,
            state: Mutex::default(),
        })
    }

    #[expect(
        clippy::unwrap_used,
        reason = "a poisoned lock is a panic of another thread that goes on"
    )]
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }
}

impl StorageInterface for InMemoryStorage {
    fn write(&self, path: &str, content: Content) -> Result<()> {
        let data = match content {
            Content::Bytes(bytes) => bytes,
            Content::Stream(stream) => {
                let data = stream_get_contents(&stream, None, -1)?.unwrap_or_default();
                rewind(&stream)?;
                data.as_bytes().to_vec()
            }
        };
        self.state().files.insert(path.to_owned(), data);
        Ok(())
    }

    fn read(&self, path: &str) -> Result<Content> {
        let content = self.state().files.get(path).cloned();
        content
            .map(Content::Bytes)
            .ok_or_else(|| Error::storage(format!("File \"{path}\" not found.")))
    }

    fn delete(&self, path: &str) -> Result<()> {
        self.state().files.remove(path);
        Ok(())
    }

    fn exists(&self, path: &str) -> Result<bool> {
        Ok(self.state().files.contains_key(path))
    }

    fn initiate(&self, upload_id: &str, metadata: &PhpArray) -> Result<()> {
        self.complete_session(upload_id, metadata)
    }

    fn store_chunk(
        &self,
        upload_id: &str,
        index: i64,
        data: &[u8],
        digest: &str,
    ) -> Result<ChunkWriteResult> {
        assert_session_exists(self, upload_id)?;
        let mut state = self.state();
        let chunks = state.chunks.entry(upload_id.to_owned()).or_default();
        if let Some(existing) = chunks.get(&index) {
            if hash_equals(sha256(existing).as_bytes(), digest.as_bytes()) {
                return Ok(ChunkWriteResult::AlreadyPresent);
            }
            return Err(different_content(index));
        }
        chunks.insert(index, data.to_vec());
        drop(state);
        Ok(ChunkWriteResult::Stored)
    }

    fn list_chunks(&self, upload_id: &str) -> Result<Vec<i64>> {
        let chunks = self.state().chunks.get(upload_id).cloned();
        Ok(chunks.unwrap_or_default().into_keys().collect())
    }

    fn get_metadata(&self, upload_id: &str) -> Result<Option<PhpArray>> {
        Ok(self.state().metadata.get(upload_id).cloned())
    }

    fn assemble(
        &self,
        upload_id: &str,
        hash_algorithm: Option<&str>,
        expires_at: Option<i64>,
    ) -> Result<AssembledUpload> {
        let (metadata, expires_at) = session_to_assemble(self, upload_id, expires_at)?;
        let mut content = Vec::new();
        for index in 0..get_int(&metadata, "totalChunks").unwrap_or_default() {
            let chunk = self
                .state()
                .chunks
                .get(upload_id)
                .and_then(|chunks| chunks.get(&index).cloned())
                .ok_or_else(|| Error::storage(format!("Missing chunk: {index}")))?;
            content.extend(chunk);
        }
        let path = self
            .completed_prefix
            .generate_path(upload_id, &metadata, expires_at);
        let assembled = AssembledUpload {
            path,
            size: i64::try_from(content.len()).unwrap_or(i64::MAX),
            hash: hash_algorithm
                .map(|algorithm| hash(&content, algorithm))
                .transpose()?,
        };
        self.write(&assembled.path, Content::Bytes(content))?;
        Ok(assembled)
    }

    fn complete_session(&self, upload_id: &str, metadata: &PhpArray) -> Result<()> {
        let mut state = self.state();
        state
            .metadata
            .insert(upload_id.to_owned(), metadata.clone());
        state.chunks.insert(upload_id.to_owned(), BTreeMap::new());
        drop(state);
        Ok(())
    }

    fn abort(&self, upload_id: &str) -> Result<()> {
        let mut state = self.state();
        state.metadata.shift_remove(upload_id);
        state.chunks.remove(upload_id);
        drop(state);
        Ok(())
    }

    fn count_pending_by_context(&self, context: &UploadContext) -> Result<i64> {
        let fingerprint = context.fingerprint();
        let count = self
            .state()
            .metadata
            .values()
            .filter(|metadata| {
                get(metadata, "completedPath").is_none() && pending_key(metadata) == fingerprint
            })
            .count();
        Ok(i64::try_from(count).unwrap_or(i64::MAX))
    }
}

impl PrunableStorageInterface for InMemoryStorage {
    fn prune(&self, max_age: i64) -> Result<()> {
        let cutoff = time() - max_age;
        let prefix = format!("{}/", self.completed_prefix.trimmed());
        let sessions = {
            let mut state = self.state();
            state.files.retain(|path, _| {
                let name = path.rsplit('/').next().unwrap_or_default();
                !(path.starts_with(&prefix) && is_expired_completed_file(name))
            });
            state.metadata.clone()
        };
        for (upload_id, metadata) in &sessions {
            Prune::of(metadata, cutoff).run(self, upload_id)?;
        }
        Ok(())
    }
}
