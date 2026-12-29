//! Port of `PrunableStorageInterface`.
//!
//! Upstream: symfony/ux-upload src/Storage/PrunableStorageInterface.php

use crate::exception::Result;

/// `PrunableStorageInterface`: a storage that can remove its old temporary
/// uploads.
pub trait PrunableStorageInterface: Send + Sync {
    /// `prune($maxAge)`: removes the completed files after their expiry and
    /// the sessions that are older than `max_age` seconds.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn prune(&self, max_age: i64) -> Result<()>;
}
