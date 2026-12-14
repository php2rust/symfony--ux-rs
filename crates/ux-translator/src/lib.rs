//! Port of symfony/ux-translator v3.6.0: dumps the Symfony translations
//! as JavaScript and TypeScript files for `@symfony/ux-translator`. See
//! README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod cache_warmer;
pub mod command;
pub mod config;
pub mod dependency_injection;
pub mod error;
pub mod intl;
pub mod message_parameters;
pub mod translations_dumper;
pub mod ux_translator_bundle;

pub use dependency_injection::service_objects::register_classes;
