//! `ProviderInterface`: turns an [`ImageTransformation`] into a URL of
//! one image service.
//!
//! Upstream: symfony/ux-image src/Provider/ProviderInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "providers, factories and renderers are shared services (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::exception::Error;
use crate::image_transformation::ImageTransformation;

/// `ProviderInterface::class`.
pub const PROVIDER_INTERFACE: &str = "Symfony\\UX\\Image\\Provider\\ProviderInterface";

/// `interface ProviderInterface`.
pub trait ProviderInterface: fmt::Debug + Send + Sync + Any {
    /// The DSN scheme this provider answers to, also the key used in the
    /// component's "operations" map.
    fn get_name(&self) -> String;

    /// `generateUrl()`.
    fn generate_url(&self, transformation: &ImageTransformation) -> Result<String, Error>;

    /// The operation names accepted in [`ImageTransformation::operations`].
    fn get_supported_operations(&self) -> Vec<String>;

    /// The output formats this provider can encode to.
    fn get_supported_formats(&self) -> Vec<String>;

    /// Whether the provider picks the output format from the request
    /// itself. True lets the renderer emit a single `<img>`; false makes it
    /// emit a `<picture>` with one `<source type>` per format.
    fn supports_auto_format(&self) -> bool;

    /// The provider as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}

/// A provider service.
pub type SharedProvider = Arc<dyn ProviderInterface>;

impl dyn ProviderInterface {
    /// `$provider instanceof T`.
    pub fn is<T: ProviderInterface>(&self) -> bool {
        self.as_any().is::<T>()
    }

    /// `downcastRef()`.
    pub fn downcast_ref<T: ProviderInterface>(&self) -> Option<&T> {
        self.as_any().downcast_ref::<T>()
    }
}
