//! Port of `ChunkWriteResult`.
//!
//! Upstream: symfony/ux-upload src/Storage/ChunkWriteResult.php

/// `ChunkWriteResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkWriteResult {
    /// `Stored`: the chunk is new.
    Stored,
    /// `AlreadyPresent`: the storage has the same chunk already.
    AlreadyPresent,
}
