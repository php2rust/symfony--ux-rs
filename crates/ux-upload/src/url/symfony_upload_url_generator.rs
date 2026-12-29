//! Port of `SymfonyUploadUrlGenerator`: signed URLs of the route
//! `ux_upload_handle`.
//!
//! Upstream: symfony/ux-upload src/Url/SymfonyUploadUrlGenerator.php

use std::fmt;
use std::sync::Arc;

use php_value::clock::time;
use php_value::php_array;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::uri_signer::{Expiration, UriSigner};
use symfony_routing::url_generator::ReferenceType;

use super::{UploadUrlGeneratorInterface, UrlGenerator};
use crate::exception::{Error, Result};

/// `SymfonyUploadUrlGenerator`.
#[derive(Clone)]
pub struct SymfonyUploadUrlGenerator {
    url_generator: Arc<dyn UrlGenerator>,
    uri_signer: Arc<UriSigner>,
    signature_expiry: i64,
}

impl SymfonyUploadUrlGenerator {
    /// The default `$signatureExpiry`, in seconds.
    pub const DEFAULT_SIGNATURE_EXPIRY: i64 = 3600;

    /// `new SymfonyUploadUrlGenerator($urlGenerator, $uriSigner,
    /// $signatureExpiry)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an expiry below one second.
    pub fn new(
        url_generator: Arc<dyn UrlGenerator>,
        uri_signer: Arc<UriSigner>,
        signature_expiry: i64,
    ) -> Result<Self> {
        if signature_expiry < 1 {
            return Err(Error::InvalidArgument(
                "The upload URL signature expiry must be at least one second.".to_owned(),
            ));
        }
        Ok(Self {
            url_generator,
            uri_signer,
            signature_expiry,
        })
    }
}

impl UploadUrlGeneratorInterface for SymfonyUploadUrlGenerator {
    fn generate_upload_url(&self, upload_id: &str) -> Result<String> {
        let url = self.url_generator.generate(
            "ux_upload_handle",
            php_array! { "uploadId" => upload_id },
            ReferenceType::AbsoluteUrl,
        )?;
        let expiration = Expiration::Timestamp(time() + self.signature_expiry);
        let signed = self
            .uri_signer
            .sign(url.as_bytes(), Some(&expiration), None)?;
        Ok(signed.to_string_lossy().into_owned())
    }

    fn verify_request(&self, request: &mut Request) -> Result<bool> {
        let uri = request.get_uri()?;
        Ok(self.uri_signer.check(uri.as_bytes(), None)?)
    }
}

impl fmt::Debug for SymfonyUploadUrlGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SymfonyUploadUrlGenerator")
            .field("signature_expiry", &self.signature_expiry)
            .finish_non_exhaustive()
    }
}
