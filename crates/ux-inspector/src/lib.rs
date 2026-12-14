//! Port of symfony/ux-inspector v3.6.0: injects the UX Inspector into the
//! HTML pages of a debug kernel and serves its module. See README.md for
//! the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod config;
pub mod controller;
pub mod dependency_injection;
pub mod error;
pub mod event_listener;
pub mod routing;
pub mod ux_inspector_bundle;

pub use dependency_injection::register_classes;
