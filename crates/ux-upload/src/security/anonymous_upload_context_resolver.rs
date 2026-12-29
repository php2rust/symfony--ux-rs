//! Port of `AnonymousUploadContextResolver`: a context without an owner.
//!
//! Upstream: symfony/ux-upload src/Security/AnonymousUploadContextResolver.php

use super::{UploadContext, UploadContextResolverInterface};
use crate::exception::Result;

/// `AnonymousUploadContextResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AnonymousUploadContextResolver;

impl UploadContextResolverInterface for AnonymousUploadContextResolver {
    fn resolve(&self) -> Result<UploadContext> {
        Ok(UploadContext::default())
    }
}
