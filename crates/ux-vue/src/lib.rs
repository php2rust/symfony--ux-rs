//! Port of symfony/ux-vue v3.6.0: the `vue_component()` Twig
//! function, the `AssetMapper` compiler of the package's JavaScript, the
//! bundle and its extension. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod asset_mapper;
pub mod dependency_injection;
pub mod twig;
pub mod vue_bundle;

pub use dependency_injection::service_objects::register_classes;
