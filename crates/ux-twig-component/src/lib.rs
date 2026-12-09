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
pub mod dependency_injection;
pub mod event;
pub mod event_listener;
pub mod mounted_component;
pub mod test;
pub mod twig;
