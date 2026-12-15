//! `NullProvider`: serves the original image, unchanged.
//!
//! Upstream: symfony/ux-image src/Provider/NullProvider.php

use std::any::Any;

use crate::exception::Error;
use crate::image_transformation::ImageTransformation;
use crate::provider::provider_interface::ProviderInterface;

/// `final class NullProvider`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NullProvider;

impl NullProvider {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Provider\\NullProvider";
}

impl ProviderInterface for NullProvider {
    fn get_name(&self) -> String {
        "null".to_owned()
    }

    fn generate_url(&self, transformation: &ImageTransformation) -> Result<String, Error> {
        Ok(transformation.path.clone())
    }

    fn get_supported_operations(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_supported_formats(&self) -> Vec<String> {
        Vec::new()
    }

    fn supports_auto_format(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
