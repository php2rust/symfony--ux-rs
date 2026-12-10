//! Port of symfony/stimulus-bundle v3.6.0: the Stimulus attributes, the
//! helper, the Twig extension, the UX package reader and the `AssetMapper`
//! controllers loader, the bundle and its extension. See README.md
//! for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod asset_mapper;
pub mod config;
pub mod dependency_injection;
pub mod dto;
pub mod helper;
pub mod stimulus_bundle;
pub mod twig;
pub mod ux;
