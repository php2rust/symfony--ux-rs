//! Port of `AbstractStorage`: what the storages have in common.
//!
//! PHP's class checks the session in `assemble()` and then calls the
//! subclass; here the storages call [`session_to_assemble()`]. The lifecycle
//! lock and the metadata rules of the two file storages are here too.
//!
//! Upstream: symfony/ux-upload src/Storage/AbstractStorage.php

use std::sync::Arc;

use php_hash::Hasher;
use php_value::clock::time;
use php_value::path::pathinfo_extension;
use php_value::stream::{Resource, fclose, feof, fread, fwrite};
use php_value::{Key, PhpArray, Value};
use symfony_lock::LockInterface;
use symfony_lock::lock_factory::{DEFAULT_TTL, LockFactory};
use symfony_lock::store::FlockStore;

use super::{AssembledUpload, StorageInterface};
use crate::exception::{Error, Result};
use crate::php::{get, get_int, get_string, get_text, hash_final, hash_init, intval, json_decode};
use crate::security::UploadContext;

/// `$completedPrefix`: the directory of the assembled files, a relative path
/// inside the storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedPrefix(String);

impl CompletedPrefix {
    /// The default prefix.
    pub const DEFAULT: &'static str = ".tmp/completed";

    /// Checks a prefix; `None` is [`Self::DEFAULT`].
    ///
    /// # Errors
    ///
    /// PHP's `\InvalidArgumentException` for an empty or an absolute path,
    /// for a NUL byte and for a `..` segment.
    pub fn new(prefix: Option<&str>) -> Result<Self> {
        let prefix = prefix.unwrap_or(Self::DEFAULT);
        let trimmed = prefix.trim_matches('/');
        if trimmed.is_empty()
            || prefix.starts_with('/')
            || prefix.contains('\0')
            || trimmed.split('/').any(|segment| segment == "..")
        {
            return Err(Error::php_invalid_argument(
                "The completed upload prefix must be a non-empty relative storage path without \"..\" segments.",
            ));
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// The prefix without a `/` at its ends.
    #[must_use]
    pub fn trimmed(&self) -> &str {
        &self.0
    }

    /// `generatePath($uploadId, $filename, $expiresAt)`: the path of an
    /// assembled file, with its expiry in the name.
    pub(crate) fn generate_path(
        &self,
        upload_id: &str,
        metadata: &PhpArray,
        expires_at: i64,
    ) -> String {
        let filename = get_string(metadata, "filename")
            .cloned()
            .unwrap_or_default();
        let extension: String = pathinfo_extension(filename.as_bytes())
            .iter()
            .filter(|byte| byte.is_ascii_alphanumeric())
            .map(|&byte| char::from(byte.to_ascii_lowercase()))
            .collect();
        let dot = if extension.is_empty() { "" } else { "." };
        format!("{}/{expires_at}-{upload_id}{dot}{extension}", self.0)
    }
}

/// The metadata of the session that `assemble()` needs, and the expiry of
/// the assembled file.
pub(crate) fn session_to_assemble(
    storage: &dyn StorageInterface,
    upload_id: &str,
    expires_at: Option<i64>,
) -> Result<(PhpArray, i64)> {
    let metadata = storage
        .get_metadata(upload_id)?
        .ok_or_else(|| Error::UploadSessionNotFound(upload_id.to_owned()))?;
    let expires_at = expires_at
        .or_else(|| get_int(&metadata, "expiresAt"))
        .unwrap_or_else(time);
    Ok((metadata, expires_at))
}

/// `assertSessionExists($uploadId)`.
pub(crate) fn assert_session_exists(storage: &dyn StorageInterface, upload_id: &str) -> Result<()> {
    storage
        .get_metadata(upload_id)?
        .map(drop)
        .ok_or_else(|| Error::UploadSessionNotFound(upload_id.to_owned()))
}

/// `pendingKey($metadata)`: the name of the directory that has a marker for
/// each open session of a context.
pub(crate) fn pending_key(metadata: &PhpArray) -> String {
    UploadContext::from_metadata(metadata).fingerprint()
}

/// The upload ID, when it is one path segment.
pub(crate) fn assert_upload_id(upload_id: &str) -> Result<&str> {
    // `$` also matches before a last newline.
    let checked = upload_id.strip_suffix('\n').unwrap_or(upload_id);
    let is_valid = !checked.is_empty()
        && checked
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    if is_valid {
        return Ok(upload_id);
    }
    Err(Error::storage(format!(
        "Invalid upload ID: \"{upload_id}\"."
    )))
}

/// The error for a chunk that is stored with other bytes.
pub(crate) fn different_content(index: i64) -> Error {
    Error::InvalidArgument(format!(
        "Chunk {index} has already been uploaded with different content."
    ))
}

/// The metadata in a `metadata.json`: a map with string keys.
pub(crate) fn decode_metadata(upload_id: &str, json: &[u8]) -> Result<PhpArray> {
    match json_decode(json)? {
        Value::Array(metadata) if metadata.keys().all(|key| matches!(key, Key::Str(_))) => {
            Ok(metadata)
        }
        _ => Err(Error::storage(format!(
            "Invalid upload metadata for \"{upload_id}\"."
        ))),
    }
}

/// Whether the name of a file in the completed prefix has the form that
/// [`CompletedPrefix::generate_path()`] gives, with an expiry in the past.
pub(crate) fn is_expired_completed_file(name: &str) -> bool {
    let name = name.strip_suffix('\n').unwrap_or(name);
    let Some((expiry, rest)) = name.split_once('-') else {
        return false;
    };
    let (id, extension) = rest
        .split_once('.')
        .map_or((rest, None), |(id, extension)| (id, Some(extension)));
    let is_generated = !expiry.is_empty()
        && expiry.bytes().all(|byte| byte.is_ascii_digit())
        && id.len() == 32
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        && extension.is_none_or(|extension| {
            !extension.is_empty() && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
        });
    is_generated && intval(expiry.as_bytes()) <= time()
}

/// What `prune()` does with a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Prune {
    /// The session is not old enough.
    Keep,
    /// The session goes.
    Abort,
    /// The session goes with its completed file.
    AbortCompleted(String),
}

impl Prune {
    /// The decision for a session with `metadata`; `cutoff` is the oldest
    /// creation time of a session that stays.
    pub(crate) fn of(metadata: &PhpArray, cutoff: i64) -> Self {
        if get_int(metadata, "expiresAt").is_some_and(|expires_at| expires_at <= time()) {
            return get_text(metadata, "completedPath").map_or(Self::Abort, Self::AbortCompleted);
        }
        let created_at = get_int(metadata, "createdAt").unwrap_or_default();
        if get(metadata, "completedPath").is_none() && created_at < cutoff {
            Self::Abort
        } else {
            Self::Keep
        }
    }

    /// Does it.
    pub(crate) fn run(&self, storage: &dyn StorageInterface, upload_id: &str) -> Result<()> {
        match self {
            Self::Keep => return Ok(()),
            Self::Abort => {}
            Self::AbortCompleted(path) => storage.delete(path)?,
        }
        storage.abort(upload_id)
    }
}

/// `$lockFactory ?? new LockFactory(new FlockStore())`.
pub(crate) fn lock_factory(factory: Option<LockFactory>) -> Result<LockFactory> {
    match factory {
        Some(factory) => Ok(factory),
        None => Ok(LockFactory::new(Arc::new(FlockStore::new(None)?))),
    }
}

/// The metadata that `prune()` reads: anything but a map has no keys.
pub(crate) fn metadata_to_prune(json: &[u8]) -> Result<PhpArray> {
    Ok(match json_decode(json)? {
        Value::Array(metadata) => metadata,
        _ => PhpArray::new(),
    })
}

/// Runs `prune` with the lifecycle lock of the upload; a session that
/// another process works on is left alone.
pub(crate) fn with_prune_lock(
    factory: &LockFactory,
    upload_id: &str,
    prune: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let lock = factory.create_lock(
        &format!("ux_upload_lifecycle_{upload_id}"),
        DEFAULT_TTL,
        true,
    );
    if !lock.acquire(false)? {
        return Ok(());
    }
    let result = prune();
    lock.release()?;
    result
}

/// The target of an assembly: the chunks go into it one after another.
pub(crate) struct Assembly<'a> {
    target: &'a Resource,
    /// The message for a write that fails.
    write_error: &'static str,
    hasher: Option<Hasher>,
    size: i64,
}

impl<'a> Assembly<'a> {
    const BLOCK_SIZE: i64 = 64 * 1024;

    pub(crate) fn new(
        target: &'a Resource,
        write_error: &'static str,
        hash_algorithm: Option<&str>,
    ) -> Result<Self> {
        Ok(Self {
            target,
            write_error,
            hasher: hash_algorithm.map(hash_init).transpose()?,
            size: 0,
        })
    }

    /// Copies the chunk `index` from `source`, and closes it.
    pub(crate) fn add(&mut self, index: i64, source: &Resource) -> Result<()> {
        let result = self.copy(index, source);
        fclose(source)?;
        result
    }

    fn copy(&mut self, index: i64, source: &Resource) -> Result<()> {
        while !feof(source)? {
            let Some(block) = fread(source, Self::BLOCK_SIZE)? else {
                return Err(Error::storage(format!("Cannot read chunk: {index}")));
            };
            if block.is_empty() {
                continue;
            }
            let length = i64::try_from(block.len()).unwrap_or(i64::MAX);
            if fwrite(self.target, block.as_bytes())? != Some(length) {
                return Err(Error::storage(self.write_error));
            }
            self.size += length;
            if let Some(hasher) = &mut self.hasher {
                hasher.update(block.as_bytes());
            }
        }
        Ok(())
    }

    /// The size and the hash of all chunks, for the file at `path`.
    pub(crate) fn finish(self, path: String) -> AssembledUpload {
        AssembledUpload {
            path,
            size: self.size,
            hash: self.hasher.map(hash_final),
        }
    }
}
