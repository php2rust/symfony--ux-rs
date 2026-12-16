//! Port of symfony/ux-toolkit v3.6.0: kits of Twig components and the
//! recipes that install them. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod assert;
pub mod command;
pub mod component;
pub mod config;
pub mod dependency;
pub mod dependency_injection;
pub mod doc;
pub mod exception;
pub mod file;
pub mod installer;
mod json_data;
pub mod kit;
pub mod markdown;
pub mod php;
pub mod preview;
pub mod recipe;
mod regex;
pub mod registry;
pub mod ux_toolkit_bundle;

pub use assert::Assert;
pub use exception::{Error, ErrorClass, Result};
pub use file::File;
use symfony_dependency_injection::class_metadata::ClassRegistry;

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    dependency_injection::service_objects::register_classes(registry);
}
