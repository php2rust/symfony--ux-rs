//! The `Symfony\UX\Upload\Security` namespace: the identity that an upload
//! is bound to.
//!
//! Upstream: none

pub mod anonymous_upload_context_resolver;
pub mod symfony_security_upload_context_resolver;
pub mod upload_context;
pub mod upload_context_resolver_interface;

pub use anonymous_upload_context_resolver::AnonymousUploadContextResolver;
pub use symfony_security_upload_context_resolver::SymfonySecurityUploadContextResolver;
pub use upload_context::UploadContext;
pub use upload_context_resolver_interface::UploadContextResolverInterface;

/// Whether an upload without an owner and without a tenant is allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnonymousUploads {
    /// `$allowAnonymous` is true.
    Allowed,
    /// `$allowAnonymous` is false.
    #[default]
    Denied,
}
