//! Port of symfony/ux-live-component v3.6.0: so far `LiveResponse`, the
//! utilities, the attributes, `LiveResponder`, the defer subscriber,
//! the DI extension, and the template map with its cache warmer.
//! See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod attribute;
pub mod command;
pub mod component;
pub mod component_tools_trait;
pub mod component_validator;
pub mod component_with_form_trait;
pub mod config;
pub mod controller;
pub mod default_action_trait;
pub mod dependency_injection;
pub mod event_listener;
pub mod exception;
pub mod form;
pub mod hydration;
pub mod live_collection_trait;
pub mod live_component_bundle;
pub mod live_component_hydrator;
pub mod live_responder;
pub mod live_response;
pub mod metadata;
pub mod serializer;
pub mod service_locator;
pub mod test;
pub mod twig;
pub mod util;
pub mod validatable_component_trait;

use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

use crate::dependency_injection::live_component_extension::COMPONENT_VALIDATOR;

/// Adds this package's classes that the container asks about to `registry`,
/// as PHP's autoloader knows them.
///
/// It is `ComponentValidator`, whose class name `LiveComponentExtension`
/// uses as a service id; `ResolveClassPass` checks that the class exists.
/// A class the registry already has keeps its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(COMPONENT_VALIDATOR).is_none() {
        registry.add_class(
            ClassMetadata::class(COMPONENT_VALIDATOR)
                .with_file("vendor://symfony/ux-live-component/src/ComponentValidator.php"),
        );
    }
}
