//! Port of symfony/ux-chartjs v3.6.0: the `Chart` model, the chart
//! builder, the `render_chart()` Twig function, the bundle and its
//! extension. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod builder;
pub mod chartjs_bundle;
pub mod dependency_injection;
pub mod model;
pub mod twig;

pub use dependency_injection::service_objects::register_classes;
