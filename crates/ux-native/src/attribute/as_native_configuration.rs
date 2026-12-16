//! Port of `Symfony\UX\Native\Attribute\AsNativeConfiguration`: marks a
//! method as a Hotwire Native configuration factory.
//!
//! The method must return a [`Configuration`](crate::Configuration). The
//! containing class must be annotated with
//! [`AsNativeConfigurationProvider`](super::AsNativeConfigurationProvider).
//! Rust has no attributes on methods: a class declares them in its
//! class metadata ([`MethodMetadata::attributes`]), which
//! [`ConfigurationCompilerPass`](crate::configuration_compiler_pass::ConfigurationCompilerPass)
//! reads as PHP's reflection does.
//!
//! [`MethodMetadata::attributes`]: symfony_dependency_injection::class_metadata::MethodMetadata
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Attribute/AsNativeConfiguration.php

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::AttributeMetadata;

/// `AsNativeConfiguration::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\Attribute\\AsNativeConfiguration";

/// `#[\Attribute(\Attribute::TARGET_METHOD)] final class
/// AsNativeConfiguration`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsNativeConfiguration {
    /// `public readonly string $path`.
    pub path: String,
}

impl AsNativeConfiguration {
    /// `new AsNativeConfiguration($path)`.
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }

    /// The attribute as class metadata records it
    /// (`#[AsNativeConfiguration('/config/ios_v1.json')]`).
    #[must_use]
    pub fn metadata(path: &str) -> AttributeMetadata {
        AttributeMetadata {
            class: CLASS.to_owned(),
            arguments: PhpArray::list([Value::from(path)]),
        }
    }

    /// `ReflectionAttribute::newInstance()`: the attribute of `metadata`,
    /// its path given by position or by name.
    #[must_use]
    pub fn from_metadata(metadata: &AttributeMetadata) -> Option<Self> {
        let path = metadata
            .arguments
            .get(&Key::Int(0))
            .or_else(|| metadata.arguments.get(&Key::from("path")))?;
        let path = path.to_php_string()?;
        Some(Self::new(path.to_string_lossy()))
    }
}
