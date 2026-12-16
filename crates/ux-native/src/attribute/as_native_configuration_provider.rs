//! Port of `Symfony\UX\Native\Attribute\AsNativeConfigurationProvider`:
//! marks a class as a Hotwire Native configuration provider.
//!
//! The class should contain one or more methods annotated with
//! [`AsNativeConfiguration`](super::AsNativeConfiguration) that return
//! `Configuration` instances. The bundle tags the services of the classes
//! that have it (`ux_native.configuration_provider`), through the
//! container's attribute autoconfiguration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Attribute/AsNativeConfigurationProvider.php

use php_value::PhpArray;
use symfony_dependency_injection::class_metadata::AttributeMetadata;

/// `AsNativeConfigurationProvider::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\Attribute\\AsNativeConfigurationProvider";

/// `#[\Attribute(\Attribute::TARGET_CLASS)] final class
/// AsNativeConfigurationProvider`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AsNativeConfigurationProvider;

impl AsNativeConfigurationProvider {
    /// The attribute as class metadata records it.
    #[must_use]
    pub fn metadata() -> AttributeMetadata {
        AttributeMetadata {
            class: CLASS.to_owned(),
            arguments: PhpArray::new(),
        }
    }
}
