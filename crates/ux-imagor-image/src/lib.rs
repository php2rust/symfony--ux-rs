//! Port of symfony/ux-imagor-image: the Imagor provider of
//! Symfony UX Image (its provider and provider factory).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]
#![expect(
    clippy::disallowed_types,
    reason = "provider factories are shared services (Arc), as PHP shares objects"
)]

pub mod imagor_provider;
pub mod imagor_provider_factory;

use std::sync::Arc;

pub use imagor_provider::{ImagorProvider, Signer};
pub use imagor_provider_factory::ImagorProviderFactory;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_ux_image::dependency_injection::service_objects::register_bridge;

/// What installing the package does in PHP: `ImagorProviderFactory`
/// becomes a loadable class, which the bundle then registers.
pub fn register(registry: &mut ClassRegistry) {
    register_bridge(
        registry,
        ImagorProviderFactory::CLASS,
        Arc::new(ImagorProviderFactory),
    );
}
