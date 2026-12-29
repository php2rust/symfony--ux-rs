//! Port of `UploadPolicySigner`: writes and reads the token of a policy.
//!
//! Upstream: symfony/ux-upload src/Policy/UploadPolicySigner.php

use std::sync::Arc;

use php_value::clock::time;
use php_value::php_array;
use symfony_http_foundation::uri_signer::UriSigner;

use super::UploadPolicy;
use crate::exception::Result;
use crate::php::{get_string, intval};
use crate::token::{Kind, check, sign};

const MAX_TOKEN_LENGTH: usize = 4096;

/// `UploadPolicySigner`.
#[derive(Debug, Clone)]
pub struct UploadPolicySigner {
    signer: Arc<UriSigner>,
    ttl: i64,
}

impl UploadPolicySigner {
    /// The default `$ttl`, in seconds.
    pub const DEFAULT_TTL: i64 = 3600;

    /// `new UploadPolicySigner($signer, $ttl)`.
    #[must_use]
    pub const fn new(signer: Arc<UriSigner>, ttl: i64) -> Self {
        Self { signer, ttl }
    }

    /// `issue($uploader, $maxSize, $allowedTypes, $maxFiles, $fieldName)`.
    ///
    /// # Errors
    ///
    /// What the signer throws.
    pub fn issue(
        &self,
        uploader: &str,
        max_size: i64,
        allowed_types: &[String],
        max_files: i64,
        field_name: Option<&str>,
    ) -> Result<String> {
        let expires_at = time() + self.ttl;
        sign(
            &self.signer,
            &php_array! {
                "k" => Kind::Policy.as_str(),
                "u" => uploader,
                "s" => max_size,
                "t" => allowed_types.join(","),
                "n" => max_files,
                "f" => field_name.unwrap_or_default(),
                "e" => expires_at,
            },
            expires_at,
        )
    }

    /// `resolve($token)`: `None` for a token that is not a valid policy.
    ///
    /// # Errors
    ///
    /// What the signer throws.
    pub fn resolve(&self, token: &[u8]) -> Result<Option<UploadPolicy>> {
        let Some(data) = check(&self.signer, token, MAX_TOKEN_LENGTH)? else {
            return Ok(None);
        };
        if !Kind::Policy.is_kind_of(&data) {
            return Ok(None);
        }
        let text = |key: &str| get_string(&data, key).and_then(|text| text.to_str());
        let (
            Some(uploader),
            Some(max_size),
            Some(types),
            Some(max_files),
            Some(field),
            Some(expiry),
        ) = (
            text("u"),
            text("s"),
            text("t"),
            text("n"),
            text("f"),
            text("e"),
        )
        else {
            return Ok(None);
        };
        let expires_at = intval(expiry.as_bytes());
        if expires_at < time() {
            return Ok(None);
        }
        Ok(Some(UploadPolicy {
            uploader: uploader.to_owned(),
            max_size: intval(max_size.as_bytes()),
            allowed_types: if types.is_empty() {
                Vec::new()
            } else {
                types.split(',').map(ToOwned::to_owned).collect()
            },
            max_files: intval(max_files.as_bytes()),
            expires_at,
            field_name: Some(field)
                .filter(|field| !field.is_empty())
                .map(ToOwned::to_owned),
        }))
    }
}
