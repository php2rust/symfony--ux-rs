//! Port of symfony/ux-react v3.6.0: the `react_component()` Twig
//! function, the `AssetMapper` compilers of the package's JavaScript, the
//! bundle and its extension. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod asset_mapper;
pub mod dependency_injection;
pub mod react_bundle;
pub mod twig;

pub use dependency_injection::service_objects::register_classes;
