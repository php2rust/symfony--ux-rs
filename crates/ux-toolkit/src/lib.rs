//! Port of symfony/ux-toolkit v3.6.0: kits of Twig components and the
//! recipes that install them. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod assert;
pub mod command;
pub mod component;
pub mod dependency;
pub mod doc;
pub mod exception;
pub mod file;
pub mod installer;
mod json_data;
pub mod kit;
pub mod markdown;
pub mod php;
pub mod preview;
pub mod recipe;
mod regex;
pub mod registry;

pub use assert::Assert;
pub use exception::{Error, ErrorClass, Result};
pub use file::File;
