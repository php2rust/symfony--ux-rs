//! Port of `TestUploadContextResolver`: one context for all requests.
//!
//! Upstream: symfony/ux-upload src/Test/TestUploadContextResolver.php

use crate::exception::Result;
use crate::security::{UploadContext, UploadContextResolverInterface};

/// `TestUploadContextResolver`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestUploadContextResolver {
    context: UploadContext,
}

impl TestUploadContextResolver {
    /// `DEFAULT_OWNER_ID`.
    pub const DEFAULT_OWNER_ID: &'static str = "user-1";

    /// `new TestUploadContextResolver($ownerId, $tenantId, $fieldName)`.
    #[must_use]
    pub const fn new(context: UploadContext) -> Self {
        Self { context }
    }
}

impl Default for TestUploadContextResolver {
    fn default() -> Self {
        Self::new(UploadContext::new(Some(Self::DEFAULT_OWNER_ID), None, None))
    }
}

impl UploadContextResolverInterface for TestUploadContextResolver {
    fn resolve(&self) -> Result<UploadContext> {
        Ok(self.context.clone())
    }
}
