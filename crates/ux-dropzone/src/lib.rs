//! Port of symfony/ux-dropzone v3.6.0: the `DropzoneType` form type, its
//! form theme, the bundle and its extension. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod dependency_injection;
pub mod dropzone_bundle;
pub mod form;

pub use dependency_injection::service_objects::register_classes;
