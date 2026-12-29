//! Port of `ResumeTokenHandler`: the token that lets a client continue its
//! upload after a page load.
//!
//! Upstream: symfony/ux-upload src/Token/ResumeTokenHandler.php

use std::sync::Arc;

use php_value::clock::time;
use php_value::php_array;
use symfony_http_foundation::uri_signer::UriSigner;

use super::{Kind, check, sign};
use crate::exception::Result;
use crate::php::{get_string, hash_equals, intval};
use crate::security::UploadContext;

const MAX_TOKEN_LENGTH: usize = 4096;

/// `ResumeTokenHandler`.
#[derive(Debug, Clone)]
pub struct ResumeTokenHandler {
    signer: Arc<UriSigner>,
    ttl: i64,
}

impl ResumeTokenHandler {
    /// The default `$ttl`, in seconds.
    pub const DEFAULT_TTL: i64 = 86_400;

    /// `new ResumeTokenHandler($signer, $ttl)`.
    #[must_use]
    pub const fn new(signer: Arc<UriSigner>, ttl: i64) -> Self {
        Self { signer, ttl }
    }

    /// `generate($uploadId, $context)`.
    ///
    /// # Errors
    ///
    /// What the signer throws.
    pub fn generate(&self, upload_id: &str, context: &UploadContext) -> Result<String> {
        let expires_at = time() + self.ttl;
        sign(
            &self.signer,
            &php_array! {
                "k" => Kind::Resume.as_str(),
                "i" => upload_id,
                "o" => context.get_owner_id().unwrap_or_default(),
                "t" => context.get_tenant_id().unwrap_or_default(),
                "f" => context.get_field_name().unwrap_or_default(),
                "e" => expires_at,
            },
            expires_at,
        )
    }

    /// `resolve($token, $context)`: the ID of the upload, or `None` for a
    /// token that is not valid in the context.
    ///
    /// # Errors
    ///
    /// What the signer throws.
    pub fn resolve(&self, token: &[u8], context: &UploadContext) -> Result<Option<String>> {
        let Some(payload) = check(&self.signer, token, MAX_TOKEN_LENGTH)? else {
            return Ok(None);
        };
        if !Kind::Resume.is_kind_of(&payload) {
            return Ok(None);
        }
        let is_same = |key: &str, expected: Option<&str>| {
            get_string(&payload, key).is_some_and(|value| {
                hash_equals(value.as_bytes(), expected.unwrap_or_default().as_bytes())
            })
        };
        if get_string(&payload, "e").is_none_or(|expiry| intval(expiry.as_bytes()) < time())
            || !is_same("o", context.get_owner_id())
            || !is_same("t", context.get_tenant_id())
            || !is_same("f", context.get_field_name())
        {
            return Ok(None);
        }
        Ok(get_string(&payload, "i")
            .and_then(|upload_id| upload_id.to_str())
            .map(ToOwned::to_owned))
    }
}
