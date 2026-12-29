//! Port of `SymfonySecurityUploadContextResolver`: the signed-in user owns
//! the upload.
//!
//! Upstream: symfony/ux-upload src/Security/SymfonySecurityUploadContextResolver.php

use std::fmt;
use std::sync::Arc;

use symfony_security_bundle::Security;

use super::{UploadContext, UploadContextResolverInterface};
use crate::exception::{Error, Result};

/// `SymfonySecurityUploadContextResolver`.
pub struct SymfonySecurityUploadContextResolver {
    security: Option<Arc<Security>>,
}

impl SymfonySecurityUploadContextResolver {
    /// `new SymfonySecurityUploadContextResolver($security)`.
    #[must_use]
    pub const fn new(security: Option<Arc<Security>>) -> Self {
        Self { security }
    }
}

impl UploadContextResolverInterface for SymfonySecurityUploadContextResolver {
    fn resolve(&self) -> Result<UploadContext> {
        let user = match &self.security {
            Some(security) => security.get_user().map_err(Error::from_shared)?,
            None => None,
        };
        Ok(UploadContext {
            owner_id: user.map(|user| user.get_user_identifier()),
            ..UploadContext::default()
        })
    }
}

impl fmt::Debug for SymfonySecurityUploadContextResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SymfonySecurityUploadContextResolver")
            .finish_non_exhaustive()
    }
}
