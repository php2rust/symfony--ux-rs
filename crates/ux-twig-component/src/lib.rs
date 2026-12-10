//! Port of symfony/ux-twig-component v3.6.0: so far the `<twig:...>`
//! syntax (`TwigPreLexer`, `ComponentLexer`), `ComponentAttributes`,
//! `ComponentTemplateFinder`, `ComponentStack`, `MountedComponent` and
//! `BlockStack`. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod anonymous_component;
pub mod attribute;
pub mod block_stack;
pub mod cache_warmer;
pub mod command;
pub mod component_attributes;
pub mod component_factory;
pub mod component_metadata;
pub mod component_properties;
pub mod component_renderer;
pub mod component_renderer_interface;
pub mod component_stack;
pub mod component_template_finder;
pub mod component_template_finder_interface;
pub mod computed_properties_proxy;
pub mod config;
pub mod data_collector;
pub mod dependency_injection;
pub mod event;
pub mod event_listener;
pub mod mounted_component;
pub mod test;
pub mod twig;
pub mod twig_component_bundle;

use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

/// Adds this package's classes that the container asks about to `registry`,
/// as PHP's autoloader knows them.
///
/// It is `ComponentAttributes`, whose class name `TwigComponentExtension`
/// uses as a service id (`ResolveClassPass` checks that the class
/// exists), and the constructor of `TwigComponentCacheWarmer`.
/// A class the registry already has keeps its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(component_attributes::CLASS).is_none() {
        registry.add_class(
            ClassMetadata::class(component_attributes::CLASS)
                .with_file("vendor://symfony/ux-twig-component/src/ComponentAttributes.php"),
        );
    }
    cache_warmer::twig_component_cache_warmer::register_classes(registry);
    dependency_injection::service_objects::register_classes(registry);
}
