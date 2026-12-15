//! Port of symfony/ux-cropperjs v3.6.0: the `CropperType` form type, the
//! `Crop` model and its `Cropper` factory, the bundle and its extension.
//! See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod cropperjs_bundle;
pub mod dependency_injection;
pub mod factory;
pub mod form;
pub mod intervention;
pub mod model;

pub use dependency_injection::service_objects::register_classes;
