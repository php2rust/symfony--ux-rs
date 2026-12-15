//! Port of symfony/ux-image v3.6.0: provider-agnostic image URLs, the
//! responsive `<img>`/`<picture>` renderer, the Twig functions and
//! components, and the bundle. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod config;
pub mod dependency_injection;
pub mod exception;
pub mod fit;
pub mod image_presets;
pub mod image_transformation;
pub mod image_url_generator;
pub mod layout;
mod php;
pub mod provider;
pub mod renderer;
pub mod twig;
pub mod ux_image_bundle;

pub use exception::{Error, ErrorClass};
pub use fit::Fit;
pub use image_presets::{ImagePresets, TransformationOptions};
pub use image_transformation::ImageTransformation;
pub use image_url_generator::{GenerateOptions, ImageUrlGenerator};
pub use layout::Layout;
