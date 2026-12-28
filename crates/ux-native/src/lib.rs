//! Port of symfony/ux-native v3.9.1: Hotwire Native for Symfony (the
//! path configurations of the iOS and Android apps, the `ux_is_native()`
//! Twig function, the request listener that tells native requests apart,
//! the command that writes the configuration files and the listener that
//! serves them in debug, the navigator that redirects the native apps to
//! the historical locations). See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod attribute;
pub mod command;
pub mod config;
pub mod configuration;
pub mod configuration_builder;
pub mod configuration_compiler_pass;
pub mod controller;
pub mod error;
pub mod event_listener;
pub mod navigation;
pub mod service_objects;
pub mod twig;
pub mod ux_native_bundle;

pub use configuration::{Configuration, Rule};
pub use configuration_builder::ConfigurationBuilder;
pub use error::Error;
use symfony_dependency_injection::class_metadata::ClassRegistry;

/// Declares to `registry` the constructors of the bundle's run-time
/// services (see [`service_objects`]).
pub fn register_classes(registry: &mut ClassRegistry) {
    service_objects::register_classes(registry);
}
