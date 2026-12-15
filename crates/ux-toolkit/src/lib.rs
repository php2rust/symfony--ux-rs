//! Port of symfony/ux-toolkit v3.6.0: kits of Twig components and the
//! recipes that install them. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod assert;
pub mod dependency;
pub mod exception;
mod php;

pub use assert::Assert;
pub use exception::{Error, ErrorClass, Result};
