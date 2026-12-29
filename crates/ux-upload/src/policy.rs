//! The `Symfony\UX\Upload\Policy` namespace: the limits of a form field, in
//! a signed token.
//!
//! Upstream: none

pub mod upload_policy;
pub mod upload_policy_signer;

pub use upload_policy::UploadPolicy;
pub use upload_policy_signer::UploadPolicySigner;
