//! Port of `UploadContextResolverInterface`.
//!
//! Upstream: symfony/ux-upload src/Security/UploadContextResolverInterface.php

use super::UploadContext;
use crate::exception::Result;

/// `UploadContextResolverInterface`: finds the identity context that an
/// upload is bound to.
pub trait UploadContextResolverInterface: Send + Sync {
    /// `resolve()`.
    ///
    /// # Errors
    ///
    /// What the source of the identity throws.
    fn resolve(&self) -> Result<UploadContext>;
}
