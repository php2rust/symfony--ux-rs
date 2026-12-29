//! Port of `UploadUrlGeneratorInterface`.
//!
//! Upstream: symfony/ux-upload src/Url/UploadUrlGeneratorInterface.php

use symfony_http_foundation::request::Request;

use crate::exception::Result;

/// `UploadUrlGeneratorInterface`: makes and checks the signed URLs of the
/// upload sessions.
pub trait UploadUrlGeneratorInterface: Send + Sync {
    /// `generateUploadUrl($uploadId)`: the URL that takes the chunks.
    ///
    /// # Errors
    ///
    /// What the router and the signer throw.
    fn generate_upload_url(&self, upload_id: &str) -> Result<String>;

    /// `verifyRequest($request)`: whether the request has a valid
    /// signature.
    ///
    /// # Errors
    ///
    /// What the request and the signer throw.
    fn verify_request(&self, request: &mut Request) -> Result<bool>;
}
